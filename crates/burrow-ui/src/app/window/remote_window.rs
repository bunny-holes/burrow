//! The windows with the screen of another computer: a window of its own for each, so that the desk stays free beside it.
//! Each has a loop of its own behind it (`burrow_app::remote_screen`), which the bin starts, since it knows the adapters.

use std::rc::Rc;

use async_channel::{Receiver, Sender};
use burrow_app::Outbox;
use burrow_app::remote_screen::{Msg, ScreenPresenter, Snapshot, State, There};
use burrow_domain::{Computer, ComputerId, ScreenSize};
use saseon::{
    AnyWindowHandle, App, AppContext as _, AsyncApp, Bounds, Context, Entity, Pixels, Size, Task,
    TitlebarOptions, WeakEntity, WindowBounds, WindowOptions, px, size,
};

use crate::pages::remote_screen::RemoteScreen;

/// Starts the loop of a window and gives back what it is told through.
pub type StartRemoteScreen = Rc<dyn Fn(State, UiScreenPresenter) -> Outbox<Msg>>;

/// The window's size at first: a 16:10 screen under the strip.
const SIZE: Size<Pixels> = size(px(1280.), px(840.));
/// The smallest that has room for the strip's controls and for signing in.
const LEAST_SIZE: Size<Pixels> = size(px(640.), px(480.));

/// What a window's loop holds to show the window: it pushes each snapshot into the channel and goes on.
pub struct UiScreenPresenter {
    to_ui: Sender<Snapshot>,
}

impl ScreenPresenter for UiScreenPresenter {
    fn present(&mut self, snapshot: Snapshot) {
        // A send fails only once the window is closed, and then nobody looks any more.
        let _ = self.to_ui.try_send(snapshot);
    }
}

/// The windows that are open, one for a computer. The desk window's root holds them and keeps them told.
pub(crate) struct RemoteWindows {
    start: StartRemoteScreen,
    open: Vec<RemoteWindow>,
}

struct RemoteWindow {
    computer: ComputerId,
    to_loop: Outbox<Msg>,
    state: WindowState,
}

enum WindowState {
    /// Dropping the task cancels the opening.
    Opening { _task: Task<()> },
    Open {
        window: AnyWindowHandle,
        /// Gone once the window is closed.
        screen: WeakEntity<RemoteScreen>,
    },
}

impl RemoteWindow {
    fn is_closed(&self) -> bool {
        matches!(&self.state, WindowState::Open { screen, .. } if screen.upgrade().is_none())
    }
}

impl RemoteWindows {
    pub(crate) fn new(start: StartRemoteScreen) -> Self {
        Self {
            start,
            open: Vec::new(),
        }
    }

    /// Tells every window what the desk knows of its computer now.
    pub(crate) fn show(&mut self, desk: &burrow_app::Snapshot) {
        self.open.retain(|open| !open.is_closed());
        for open in &self.open {
            let there = There::of(desk, &open.computer);
            open.to_loop.send(Msg::Desk(there));
        }
    }

    /// Opens a window for the screen of `computer`, or brings the one there is to the front.
    pub(crate) fn open(&mut self, computer: Computer, there: There, cx: &mut Context<Self>) {
        self.open.retain(|open| !open.is_closed());
        if let Some(open) = self.open.iter().find(|open| open.computer == computer.id) {
            if let WindowState::Open { window, .. } = &open.state {
                // Fails only when the window closed in the meantime, and then the next press opens another.
                let _ = window.update(cx, |_, window, _| window.activate_window());
            }
            return;
        }
        let (to_ui, from_loop) = async_channel::unbounded();
        // The window says how much room it has once it is laid out; until then nobody signs in.
        let state = State::new(computer.clone(), ScreenSize::nearest(0, 0, 100));
        let first = state.snapshot();
        let to_loop = (self.start)(state, UiScreenPresenter { to_ui });
        to_loop.send(Msg::Desk(there));
        let id = computer.id.clone();
        let opening = open_window(&computer, first, to_loop.clone(), cx);
        self.open.push(RemoteWindow {
            computer: computer.id,
            to_loop,
            state: WindowState::Opening {
                _task: cx.spawn(async move |windows, cx| {
                    let opened = opening.await;
                    windows
                        .update(cx, |windows, cx| windows.opened(&id, opened, from_loop, cx))
                        .ok();
                }),
            },
        });
    }

    fn opened(
        &mut self,
        computer: &ComputerId,
        opened: saseon::Result<(AnyWindowHandle, Entity<RemoteScreen>)>,
        from_loop: Receiver<Snapshot>,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.open.iter().position(|open| &open.computer == computer) else {
            return;
        };
        let Ok((window, screen)) = opened else {
            // Its loop has no window to show anything in.
            self.open.remove(at).to_loop.send(Msg::Close);
            return;
        };
        let screen = screen.downgrade();
        self.open[at].state = WindowState::Open {
            window,
            screen: screen.clone(),
        };
        cx.spawn(async move |_, cx| deliver(from_loop, window, screen, cx).await)
            .detach();
    }
}

/// Whether `window` is one of these.
#[cfg_attr(
    not(any(target_os = "macos", test)),
    expect(dead_code, reason = "only on the Mac does the desk go and leave them")
)]
pub(crate) fn shows_another_computer(window: AnyWindowHandle, cx: &App) -> bool {
    saseon::window::view::<RemoteScreen>(window, cx).is_some()
}

fn open_window(
    computer: &Computer,
    first: Snapshot,
    to_loop: Outbox<Msg>,
    cx: &mut App,
) -> Task<saseon::Result<(AnyWindowHandle, Entity<RemoteScreen>)>> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, SIZE, cx))),
        window_min_size: Some(LEAST_SIZE),
        // The screen draws its own strip (`StripView`), so saseon draws none above it.
        titlebar: Some(TitlebarOptions {
            title: Some(computer.name.to_string().into()),
            appears_transparent: true,
            ..TitlebarOptions::default()
        }),
        ..WindowOptions::default()
    };
    saseon::open_window(options, cx, move |window, cx| {
        cx.new(|cx| RemoteScreen::new(first, move |msg| to_loop.send(msg), window, cx))
    })
}

/// Hands the window what its loop shows, the newest of what waits: a picture that was passed is not drawn. It ends with
/// the window, or with its loop.
async fn deliver(
    from_loop: Receiver<Snapshot>,
    window: AnyWindowHandle,
    screen: WeakEntity<RemoteScreen>,
    cx: &mut AsyncApp,
) {
    while let Ok(mut latest) = from_loop.recv().await {
        while let Ok(newer) = from_loop.try_recv() {
            latest = newer;
        }
        let shown = window.update(cx, |_, window, cx| {
            screen.update(cx, |screen, cx| screen.show(latest, window, cx))
        });
        if !matches!(shown, Ok(Ok(()))) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use burrow_app::mailbox;
    use burrow_app::port::remote_screen::{Picture, Pointer};
    use burrow_app::remote_screen::Stage;
    use burrow_testkit::build::computer;
    use saseon::theme::{Theme, ThemeMode};
    use saseon::{Entity, TestAppContext};

    use super::*;
    use crate::app::theme;

    /// The loops of the windows, played by the test: what each is told, and what each shows.
    #[derive(Default)]
    struct Loops {
        told: Vec<burrow_app::Inbox<Msg>>,
        shows: Vec<UiScreenPresenter>,
    }

    fn windows(cx: &mut TestAppContext) -> (Entity<RemoteWindows>, Rc<RefCell<Loops>>) {
        let loops = Rc::new(RefCell::new(Loops::default()));
        let started = Rc::clone(&loops);
        let start: StartRemoteScreen = Rc::new(move |_, presenter| {
            let (window, told) = mailbox();
            let mut loops = started.borrow_mut();
            loops.told.push(told);
            loops.shows.push(presenter);
            window
        });
        let windows = cx.update(|cx| {
            saseon::init(cx);
            cx.set_global(Theme::new(theme::SCHEME, ThemeMode::Light));
            cx.new(|_| RemoteWindows::new(start))
        });
        (windows, loops)
    }

    fn there() -> There {
        let desk = burrow_app::State::new(
            computer("this", "this-mac"),
            burrow_testkit::build::fingerprint(1),
        );
        There::of(&desk.snapshot(), &computer("tei", "able-tei").id)
    }

    fn open(windows: &Entity<RemoteWindows>, name: &str, cx: &mut TestAppContext) {
        windows.update(cx, |windows, cx| {
            windows.open(computer(name, name), there(), cx);
        });
        cx.run_until_parked();
    }

    #[saseon::test]
    fn each_computer_has_one_window_and_a_loop_behind_it(cx: &mut TestAppContext) {
        let (windows, loops) = windows(cx);

        open(&windows, "able-tei", cx);
        assert_eq!(cx.windows().len(), 1);
        assert_eq!(
            loops.borrow().told[0].receive(),
            Msg::Desk(there()),
            "it hears first what the desk knows"
        );
        open(&windows, "able-tei", cx);
        assert_eq!(cx.windows().len(), 1, "it comes to the front");
        open(&windows, "desk-pc", cx);
        assert_eq!(cx.windows().len(), 2);
        assert_eq!(loops.borrow().told.len(), 2);
    }

    #[saseon::test]
    fn only_a_window_with_a_screen_shows_another_computer(cx: &mut TestAppContext) {
        let (windows, _loops) = windows(cx);
        open(&windows, "able-tei", cx);
        let screen = cx.windows()[0];
        cx.add_empty_window();
        let other = cx.windows()[1];

        cx.update(|cx| {
            assert!(shows_another_computer(screen, cx));
            assert!(!shows_another_computer(other, cx));
        });
    }

    #[saseon::test]
    fn a_window_shows_what_its_loop_gives_and_another_comes_after_it_closed(
        cx: &mut TestAppContext,
    ) {
        let (windows, loops) = windows(cx);
        open(&windows, "able-tei", cx);
        let snapshot = |stage| Snapshot {
            computer: computer("able-tei", "able-tei"),
            is_reachable: true,
            round_trip: None,
            stage,
            typing: false,
        };
        let shown = Stage::Shown {
            picture: Picture {
                width: 200,
                height: 100,
                tiles: [].into(),
            },
            pointer: Pointer::Arrow,
        };
        let window = cx.windows()[0];
        let mut seen = saseon::VisualTestContext::from_window(window, cx);
        assert!(seen.debug_bounds("remote-sign-in").is_some());

        for stage in [Stage::SigningIn, shown] {
            loops.borrow_mut().shows[0].present(snapshot(stage));
        }
        seen.run_until_parked();
        assert!(seen.debug_bounds("remote-screen").is_some());

        seen.update(|window, _| window.remove_window());
        cx.run_until_parked();
        open(&windows, "able-tei", cx);
        assert_eq!(cx.windows().len(), 1);
        assert_eq!(loops.borrow().told.len(), 2, "with a loop of its own");
    }
}
