//! The `Presenter` adapter: snapshots go from the core thread to the screen through one channel.

use async_channel::{Receiver, Sender};
use burrow_app::Snapshot;
use burrow_app::port::presenter::Presenter;
use gpui::{App, WeakEntity};

use crate::pages::desk::DeskScreen;

/// What the core holds to show the screen: it pushes each snapshot into the channel and goes on.
pub struct UiPresenter {
    to_ui: Sender<Snapshot>,
}

impl Presenter for UiPresenter {
    fn present(&mut self, snapshot: Snapshot) {
        // A send fails only when the window is gone and nobody receives. The core keeps running without a window
        // (a later `--headless`), so this is not an error.
        let _ = self.to_ui.try_send(snapshot);
    }
}

pub(crate) fn channel() -> (UiPresenter, Receiver<Snapshot>) {
    let (to_ui, from_core) = async_channel::unbounded();
    (UiPresenter { to_ui }, from_core)
}

/// Starts the foreground task that shows each snapshot on the desk. It ends with the channel or the screen.
pub(crate) fn show_snapshots(
    from_core: Receiver<Snapshot>,
    desk: WeakEntity<DeskScreen>,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        while let Ok(mut latest) = from_core.recv().await {
            // The screen needs only the newest one: what came meanwhile is already stale.
            while let Ok(newer) = from_core.try_recv() {
                latest = newer;
            }
            if desk.update(cx, |desk, cx| desk.show(&latest, cx)).is_err() {
                break;
            }
        }
    })
    .detach();
}
