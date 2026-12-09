//! Opening the window.

use gpui::{App, AppContext, WindowOptions};

use crate::app::notifier::{self, UiPresenter};
use crate::app::theme;
use crate::pages::desk::DeskScreen;
use crate::shared::assets;

/// Registers the fonts, opens the desk window and returns the `Presenter` to give the core. The window's size and
/// frame come with the window chrome.
pub fn open_desk(cx: &mut App) -> UiPresenter {
    assets::load_fonts(cx);
    let (presenter, from_core) = notifier::channel();
    cx.open_window(WindowOptions::default(), move |window, cx| {
        theme::follow_appearance(window, cx);
        let desk = cx.new(|_| DeskScreen::new());
        notifier::show_snapshots(from_core, desk.downgrade(), cx);
        desk
    })
    .detach();
    presenter
}

#[cfg(test)]
mod tests {
    use burrow_app::port::presenter::Presenter;
    use burrow_app::{DiscoveryStatus, Snapshot};
    use burrow_domain::Nearby;
    use burrow_testkit::build::{computer, nearby};
    use gpui::{TestAppContext, VisualTestContext, WindowHandle};

    use super::*;

    fn snapshot_with(shelf: Vec<Nearby>) -> Snapshot {
        Snapshot {
            this_computer: computer("this", "this-mac"),
            shelf,
            notice: None,
            discovery: DiscoveryStatus::Looking,
        }
    }

    fn the_desk_window(cx: &TestAppContext) -> WindowHandle<DeskScreen> {
        let windows = cx.windows();
        assert_eq!(windows.len(), 1, "one window is open");
        windows[0]
            .downcast::<DeskScreen>()
            .expect("the window shows the desk")
    }

    fn card_names(cx: &TestAppContext) -> Vec<String> {
        the_desk_window(cx)
            .read_with(cx, |desk, _| desk.card_names())
            .expect("the window is open")
    }

    #[gpui::test]
    fn opening_the_desk_shows_what_the_core_presents(cx: &mut TestAppContext) {
        let mut presenter = cx.update(open_desk);
        cx.run_until_parked();
        assert_eq!(card_names(cx), Vec::<String>::new());

        presenter.present(snapshot_with(vec![
            nearby("air", "air-13"),
            nearby("pi", "pi-zero"),
        ]));
        cx.run_until_parked();

        assert_eq!(card_names(cx), ["air-13", "pi-zero"]);
        let mut window = VisualTestContext::from_window(the_desk_window(cx).into(), cx);
        assert!(window.debug_bounds("shelf-card-air").is_some());
        assert!(window.debug_bounds("shelf-card-pi").is_some());
    }

    #[gpui::test]
    fn only_the_latest_snapshot_is_shown(cx: &mut TestAppContext) {
        let mut presenter = cx.update(open_desk);
        cx.run_until_parked();

        presenter.present(snapshot_with(vec![nearby("air", "air-13")]));
        presenter.present(snapshot_with(vec![
            nearby("air", "air-13"),
            nearby("pi", "pi-zero"),
        ]));
        presenter.present(snapshot_with(vec![nearby("pi", "pi-zero")]));
        cx.run_until_parked();

        assert_eq!(card_names(cx), ["pi-zero"]);
    }

    #[gpui::test]
    fn a_closed_window_does_not_stop_the_core(cx: &mut TestAppContext) {
        let mut presenter = cx.update(open_desk);
        cx.run_until_parked();
        the_desk_window(cx)
            .update(cx, |_, window, _| window.remove_window())
            .expect("the window is open");
        cx.run_until_parked();

        // The first snapshot after the close ends the screen's task; the next one finds no receiver.
        presenter.present(snapshot_with(vec![nearby("air", "air-13")]));
        cx.run_until_parked();
        presenter.present(snapshot_with(vec![nearby("pi", "pi-zero")]));
        cx.run_until_parked();

        assert_eq!(cx.windows(), vec![]);
    }
}
