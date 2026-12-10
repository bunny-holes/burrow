//! Burrow: one keyboard and mouse across the computers on your desk.
//!
//! The bin only picks the adapters and wires them to the core and the window; it decides nothing.

#![forbid(unsafe_code)]

mod clock;
mod desk;
mod logging;
mod this_computer;

use anyhow::{Context, anyhow};
use burrow_app::identity_key;
use burrow_app::port::store::IdentityKey;
use burrow_net::{Identity, QuicTransport};
use burrow_store::FileStore;
use tokio::runtime::Builder;

/// The folder under the user's data folder that holds the identity key. Debug and release builds are different apps
/// (`desk::APP_ID`) with a folder each, so a debug build never takes the key a release build trusts, or the other way
/// round: one fingerprint is one computer, and a test run must not be able to spoil the real one. On macOS this is the
/// last part of the bundle id.
const DATA_FOLDER: &str = if cfg!(debug_assertions) {
    "burrow.dev"
} else {
    "burrow"
};

fn main() -> anyhow::Result<()> {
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
