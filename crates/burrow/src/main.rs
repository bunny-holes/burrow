//! Burrow: one keyboard and mouse across the computers on your desk.
//!
//! The bin only picks the adapters and wires them to the core and the window; it decides nothing. On macOS and Linux
//! the core and the window run in one process. On Windows the core runs in Burrow's service, as SYSTEM in the session
//! on the computer's own screen, and `burrow` opens the window alone, which talks to it over a pipe.

#![forbid(unsafe_code)]
// A GUI program on Windows, in every build: Windows opens no console for it. The log goes to a file there (`logging`),
// and the installation has one for a terminal beside it (`programs`). Elsewhere the attribute does nothing.
#![windows_subsystem = "windows"]

mod app_bundle;
mod cli;
mod clock;
mod command;
mod core;
#[cfg(not(windows))]
mod desk;
mod logging;
mod only_one;
#[cfg(target_os = "macos")]
mod permissions;
#[cfg_attr(
    not(windows),
    expect(
        dead_code,
        reason = "only an installation on Windows has two programs; built everywhere so every OS checks it"
    )
)]
mod programs;
mod remote_screens;
mod service;
mod this_computer;
#[cfg(test)]
mod two_computers;
mod window;

use anyhow::anyhow;
use burrow_commands::Endpoint;
#[cfg(not(windows))]
use burrow_commands::{LocalCommands, SshRemote};
use burrow_store::FileStore;
use tokio::runtime::{Builder, Runtime};

use crate::command::Command;

/// The Windows AUMID and Linux application id. On macOS, `cargo xtask mac` sets the same bundle id.
/// Debug and release builds are the same app and share permissions and notification settings.
pub(crate) const APP_ID: &str = "io.github.bunny-holes.burrow";
pub(crate) const APP_NAME: &str = "Burrow";

/// Debug and release builds share this data folder so this computer keeps the same identity key and desk.
/// On macOS this is the last part of the bundle id.
const DATA_FOLDER: &str = "burrow";

fn main() -> anyhow::Result<()> {
    // Before the log starts: starting it would set aside the log of the Burrow that runs.
    #[cfg(target_os = "macos")]
    if std::env::args().any(|arg| arg == "--check-permissions") {
        return permissions::print();
    }
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    if arguments == ["--version"] {
        use std::io::Write as _;
        writeln!(
            std::io::stdout().lock(),
            "{APP_NAME} {}",
            env!("CARGO_PKG_VERSION")
        )?;
        return Ok(());
    }
    // A command from a terminal asks the running app and ends; it opens no window and writes no log.
    if let Some(cli) = cli::parse(&arguments) {
        std::process::exit(cli::run(cli, &where_burrow_listens(&data_folder()?)));
    }
    let command = command::parse(&arguments).ok_or_else(|| {
        anyhow!(
            "`{}` is not understood\n\n{}",
            arguments.join(" "),
            cli::USAGE
        )
    })?;
    match command {
        Command::Desk(sharing) => open_desk(sharing),
        // The Library is the app's stories with no core behind them.
        #[cfg(debug_assertions)]
        Command::Library => {
            logging::start();
            application().run(burrow_ui::open_library);
            Ok(())
        }
        Command::Service(service) => service::run_command(service),
    }
}

fn application() -> saseon::Application {
    saseon::platform::application().with_assets(burrow_ui::assets())
}

/// The runtime the connections run on, and on Windows the pipe to the core. It lives until the process ends.
fn network_runtime() -> anyhow::Result<Runtime> {
    Builder::new_multi_thread()
        .enable_all()
        .thread_name("net")
        .build()
        .map_err(|error| anyhow!("no runtime for the network: {error}"))
}

fn data_folder() -> anyhow::Result<FileStore> {
    FileStore::in_data_folder(DATA_FOLDER)
        .map_err(|error| anyhow!("no data folder for this computer: {error}"))
}

/// Where the Burrow that runs takes commands.
#[cfg(not(windows))]
fn where_burrow_listens(store: &FileStore) -> Endpoint {
    Endpoint::of_data_folder(store.folder())
}

/// Where the Burrow that runs takes commands: its core is the service's, one for the computer.
#[cfg(windows)]
fn where_burrow_listens(_: &FileStore) -> Endpoint {
    Endpoint::of_this_computer()
}

/// The desk window. A GUI program on Windows has no console to print an error that stops it to, so the log keeps it
/// too.
fn open_desk(sharing: burrow_app::Sharing) -> anyhow::Result<()> {
    #[cfg(windows)]
    if programs::open_the_window_from_a_terminal()
        .map_err(|error| anyhow!("the program that opens the desk did not start: {error}"))?
    {
        return Ok(());
    }
    // Before the log starts: starting it would set aside the log of the Burrow that runs.
    let store = data_folder()?;
    let _claim = match only_one::start(&store, &where_burrow_listens(&store)) {
        only_one::Start::Run(claim) => claim,
        only_one::Start::End => return Ok(()),
        only_one::Start::SayWhy(why) => {
            application().run(move |cx| window::open_saying(cx, why));
            return Err(anyhow!(why));
        }
    };
    logging::start();
    run_desk(sharing).inspect_err(|error| tracing::error!("Burrow could not start: {error:#}"))
}

/// The window, with the core on a thread of this process.
#[cfg(not(windows))]
fn run_desk(sharing: burrow_app::Sharing) -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    permissions::warn_outside_the_app();

    let app = application();
    // A press on the Dock's icon while no window of Burrow is on the screen.
    #[cfg(target_os = "macos")]
    app.on_reopen(burrow_ui::bring_desk_forward);
    let runtime = network_runtime()?;
    let handle = runtime.handle().clone();
    let store = data_folder()?;
    let commands = LocalCommands::new(where_burrow_listens(&store), handle.clone());
    let core = core::Core::new(
        store,
        handle.clone(),
        commands,
        SshRemote::system(),
        sharing,
    )?;
    app.run(move |cx| desk::open(cx, core, handle));
    // It lives until the process ends, which is now: the screens that are open end with it, not before it.
    std::mem::forget(runtime);
    Ok(())
}

/// The window alone: its core runs in Burrow's service. Without a core, a window says why.
#[cfg(windows)]
fn run_desk(_sharing: burrow_app::Sharing) -> anyhow::Result<()> {
    let runtime = network_runtime()?;
    match burrow_pipe::reach(runtime.handle(), burrow_pipe::CoreOfThisComputer) {
        Ok(core) => {
            let handle = runtime.handle().clone();
            application().run(move |cx| window::open(cx, core, handle));
            // As on the other systems: it ends with the process, and the screens that are open with it.
            std::mem::forget(runtime);
            Ok(())
        }
        Err(error) => {
            let why = window::why(&error);
            tracing::error!("Burrow has no desk to show: {why}");
            application().run(move |cx| window::open_without_core(cx, &error));
            Err(anyhow!(why))
        }
    }
}
