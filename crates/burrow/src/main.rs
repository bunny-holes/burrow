//! Burrow: one keyboard and mouse across the computers on your desk.
//!
//! The bin only picks the adapters and wires them to the core and the window; it decides nothing. On macOS and Linux
//! the core and the window run in one process. On Windows the core runs in Burrow's service, as SYSTEM in the session
//! on the computer's own screen, and `burrow` opens the window alone, which talks to it over a pipe.

#![forbid(unsafe_code)]

mod clock;
mod command;
mod core;
#[cfg(not(windows))]
mod desk;
mod logging;
mod service;
mod this_computer;
mod window;

use anyhow::anyhow;
use tokio::runtime::{Builder, Runtime};

use crate::command::Command;

/// The Windows AUMID and Linux application id. On macOS, `scripts/bundle-macos.sh` sets the same bundle id.
/// Debug and release builds are the same app and share permissions and notification settings.
pub(crate) const APP_ID: &str = "io.github.bunny-holes.burrow";
pub(crate) const APP_NAME: &str = "Burrow";

fn main() -> anyhow::Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let command = command::parse(&arguments).ok_or_else(|| {
        anyhow!(
            "`{}` is not understood\n{}",
            arguments.join(" "),
            command::USAGE
        )
    })?;
    match command {
        Command::Desk => open_desk(),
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

fn application() -> gpui::Application {
    gpui_platform::application().with_assets(burrow_ui::Assets)
}

/// The runtime the connections run on, and on Windows the pipe to the core. It lives until the process ends.
fn network_runtime() -> anyhow::Result<Runtime> {
    Builder::new_multi_thread()
        .enable_all()
        .thread_name("net")
        .build()
        .map_err(|error| anyhow!("no runtime for the network: {error}"))
}

/// The window, with the core on a thread of this process.
#[cfg(not(windows))]
fn open_desk() -> anyhow::Result<()> {
    /// Debug and release builds share this data folder so this computer keeps the same identity key and desk.
    /// On macOS this is the last part of the bundle id.
    const DATA_FOLDER: &str = "burrow";

    logging::start();
    let app = application();
    let runtime = network_runtime()?;
    let store = burrow_store::FileStore::in_data_folder(DATA_FOLDER)
        .map_err(|error| anyhow!("no data folder for this computer: {error}"))?;
    let core = core::Core::new(store, runtime.handle().clone())?;
    app.run(move |cx| desk::open(cx, core));
    Ok(())
}

/// The window alone: its core runs in Burrow's service.
#[cfg(windows)]
fn open_desk() -> anyhow::Result<()> {
    logging::start();
    let runtime = network_runtime()?;
    let core = burrow_pipe::connect(runtime.handle()).map_err(|error| match error {
        burrow_pipe::Error::NoCore => anyhow!(
            "{error}: install it with `burrow service install` in a terminal opened with \"Run as administrator\""
        ),
        error => anyhow!(error),
    })?;
    let pipe_runtime = runtime.handle().clone();
    application().run(move |cx| window::open(cx, &pipe_runtime, core));
    Ok(())
}
