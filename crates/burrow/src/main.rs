//! Burrow: one keyboard and mouse across the computers on your desk.
//!
//! The bin only picks the adapters and wires them to the core and the window; it decides nothing.

#![forbid(unsafe_code)]
// A GUI program on Windows, in every build: Windows opens no console for it. The log goes to a file there (`logging`).
// Elsewhere the attribute does nothing.
#![windows_subsystem = "windows"]

mod cli;
mod clock;
mod desk;
mod logging;
mod this_computer;

use anyhow::{Context, anyhow};
use burrow_app::identity_key;
use burrow_app::port::store::IdentityKey;
use burrow_commands::Endpoint;
use burrow_net::{Identity, QuicTransport};
use burrow_store::FileStore;
use tokio::runtime::Builder;

/// Debug and release builds share this data folder so this computer keeps the same identity key and desk.
/// On macOS this is the last part of the bundle id.
const DATA_FOLDER: &str = "burrow";

fn main() -> anyhow::Result<()> {
    // A command from a terminal asks the running app and ends; it opens no window and writes no log.
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    if let Some(command) = cli::parse(&arguments) {
        let store = FileStore::in_data_folder(DATA_FOLDER)
            .map_err(|error| anyhow!("no data folder for this computer: {error}"))?;
        std::process::exit(cli::run(command, &Endpoint::of_data_folder(store.folder())));
    }

    logging::start();
    // A GUI program on Windows has no console to print the error to, so the log keeps it too.
    run().inspect_err(|error| tracing::error!("Burrow could not start: {error:#}"))
}

fn run() -> anyhow::Result<()> {
    let app = gpui_platform::application().with_assets(burrow_ui::Assets);

    // The Library is the app's stories with no core behind them.
    #[cfg(debug_assertions)]
    {
        if std::env::args().any(|arg| arg == "--library") {
            app.run(burrow_ui::open_library);
            return Ok(());
        }
    }

    // The runtime lives until the window is closed: the connections run on it.
    let runtime = Builder::new_multi_thread()
        .enable_all()
        .thread_name("net")
        .build()
        .map_err(|error| anyhow!("no runtime for the network: {error}"))?;
    let mut store = FileStore::in_data_folder(DATA_FOLDER)
        .map_err(|error| anyhow!("no data folder for this computer: {error}"))?;
    tracing::info!(
        data_folder = %store.folder().display(),
        "{} {} starting",
        desk::APP_NAME,
        env!("CARGO_PKG_VERSION")
    );
    let key = identity_key(&mut store, || {
        let new = Identity::generate().context("no key for this computer")?;
        Ok::<_, anyhow::Error>(IdentityKey::new(new.key().to_vec()))
    })
    .context("the identity key of this computer could not be kept or read")?;
    let identity = Identity::from_key(key.as_bytes()).map_err(|error| {
        anyhow!("the identity key kept in the data folder cannot be read: {error}")
    })?;
    let this_fingerprint = identity.fingerprint();
    let this_computer = this_computer::new(this_fingerprint);
    let transport = QuicTransport::new(identity, runtime.handle().clone());
    let commands = burrow_commands::LocalCommands::new(
        Endpoint::of_data_folder(store.folder()),
        runtime.handle().clone(),
    );

    app.run(move |cx| {
        desk::open(
            cx,
            this_computer,
            this_fingerprint,
            desk::Adapters {
                transport,
                store,
                commands,
            },
        );
    });
    Ok(())
}
