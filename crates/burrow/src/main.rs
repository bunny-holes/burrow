//! Burrow: one keyboard and mouse across the computers on your desk.
//!
//! The bin only picks the adapters and wires them to the core and the window; it decides nothing.

#![forbid(unsafe_code)]

mod app_bundle;
mod clock;
mod desk;
mod logging;
#[cfg(target_os = "macos")]
mod permissions;
mod this_computer;

use anyhow::{Context, anyhow};
use burrow_app::identity_key;
use burrow_app::port::store::IdentityKey;
use burrow_net::{Identity, QuicTransport};
use burrow_store::FileStore;
use tokio::runtime::Builder;

/// Debug and release builds share this data folder so this computer keeps the same identity key and desk.
/// On macOS this is the last part of the bundle id.
const DATA_FOLDER: &str = "burrow";

fn main() -> anyhow::Result<()> {
    // Before the log starts: starting it would set aside the log of the Burrow that runs.
    #[cfg(target_os = "macos")]
    if std::env::args().any(|arg| arg == "--check-permissions") {
        return permissions::print();
    }
    logging::start();
    let app = gpui_platform::application().with_assets(burrow_ui::Assets);

    // The Library is the app's stories with no core behind them.
    #[cfg(debug_assertions)]
    {
        if std::env::args().any(|arg| arg == "--library") {
            app.run(burrow_ui::open_library);
            return Ok(());
        }
    }

    #[cfg(target_os = "macos")]
    permissions::warn_outside_the_app();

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

    app.run(move |cx| desk::open(cx, this_computer, this_fingerprint, transport, store));
    Ok(())
}
