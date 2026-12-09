//! Burrow: one keyboard and mouse across the computers on your desk.
//!
//! The bin only picks the adapters and wires them to the core and the window; it decides nothing.

#![forbid(unsafe_code)]

mod clock;
mod desk;
mod logging;
mod this_computer;

use anyhow::anyhow;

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

    app.run(move |cx| desk::open(cx, this_computer));
    Ok(())
}
