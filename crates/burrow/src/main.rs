//! Burrow: one keyboard and mouse across the computers on your desk.
//!
//! The bin only picks the adapters and wires them to the core and the window; it decides nothing.

#![forbid(unsafe_code)]

mod clock;
mod desk;
mod logging;
mod this_computer;

use anyhow::anyhow;
use burrow_net::{Identity, QuicTransport};
use tokio::runtime::Builder;

fn main() -> anyhow::Result<()> {
    logging::start();
    let this_computer = this_computer::new()
        .map_err(|error| anyhow!("no random bytes for this computer's id: {error}"))?;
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
    let identity = Identity::generate()
        .map_err(|error| anyhow!("no certificate for this computer: {error}"))?;
    let this_fingerprint = identity.fingerprint();
    let transport = QuicTransport::new(identity, runtime.handle().clone());

    app.run(move |cx| desk::open(cx, this_computer, this_fingerprint, transport));
    Ok(())
}
