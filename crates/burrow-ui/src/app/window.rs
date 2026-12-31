//! Opening the window: its size and its options. saseon's `open_window` takes the system's frame off and the
//! window draws saseon's (`WindowView`).

mod api;
mod debug_window;
mod no_desk_view;
mod no_desk_window;
mod places;
mod remote_window;
mod return_keys;
mod return_keys_view;
mod run_button_view;
mod tabs_view;
mod title_bar_view;
mod toolbar_view;
mod window_view;

use burrow_app::{Msg, Outbox};
use burrow_domain::WindowFocus;
use saseon::Theme;
use saseon::space::Space;
use saseon::title_bar::TITLE_BAR_HEIGHT;
use saseon::{
    App, AppContext, Bounds, Context, Pixels, Size, TitlebarOptions, Window, WindowBounds,
    WindowOptions, px, size,
};

use crate::app::keymap;
use crate::app::motion;
use crate::app::notifier::{self, UiAdapters};
use crate::app::root::{Parts, Root};
use crate::app::theme;
use crate::pages::desk::{DeskScreen, Notices, PairingScreen};

pub(crate) use api::{sharing_state, show_return_keys};
pub(crate) use debug_window::{DebugWindow, open_debug};
pub(crate) use no_desk_view::NoDeskView;
#[cfg(debug_assertions)]
pub(crate) use no_desk_window::NO_DESK_WIDTH;
pub use no_desk_window::open_no_desk;
pub(crate) use places::PlacesScreen;
#[cfg(debug_assertions)]
pub(crate) use places::{
    At, ListActions, PlaceButtonView, PlaceForm, PlaceListView, PlaceRow, PlacesState,
};
pub(crate) use remote_window::RemoteWindows;
#[cfg(target_os = "macos")]
pub(crate) use remote_window::shows_another_computer;
pub use remote_window::{StartRemoteScreen, UiScreenPresenter};
pub(crate) use return_keys::ReturnKeys;
#[cfg(target_os = "macos")]
pub(crate) use return_keys::ReturnKeysWindow;
#[cfg(debug_assertions)]
pub(crate) use return_keys_view::{RETURN_SIZE, ReturnKeysView};
pub(crate) use tabs_view::{Page, TabsActions, TabsView};
pub(crate) use title_bar_view::TitleBarView;
// For the Library, which draws the draft's toolbar as it stands in each state.
use toolbar_view::TOOLBAR_HEIGHT;
#[cfg(debug_assertions)]
pub(crate) use toolbar_view::ToolbarFacts;
pub(crate) use toolbar_view::{Running, SharingState, ToolbarState, ToolbarView};
pub(crate) use window_view::{WindowActions, WindowView};

/// The desk window's size: the draft's window, measured on a 1600px-wide page.
pub(crate) const DESK_SIZE: Size<Pixels> = size(px(1312.), px(841.));

/// The desk window stands in the middle of the screen. `saseon::open_window` takes its system frame off.
fn desk_window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None, DESK_SIZE, cx,
        ))),
        // The desk draws its own title bar (`TitleBarView`), so saseon draws no strip above it.
        titlebar: Some(TitlebarOptions {
            appears_transparent: true,
            ..TitlebarOptions::default()
        }),
        ..WindowOptions::default()
    }
}

/// Registers the fonts, opens the desk window and returns the `Presenter` and `Notifier` to give the core. A notice
/// the core leaves to the OS goes out as a banner, with or without the window. The window tells the core
/// through `to_core` whenever it gains or loses the OS focus, so the core can choose where a notice shows. The window
/// has no system frame: it draws saseon's, the title bar and the cut-corner plate. Pressing a banner brings the window
/// forward and puts the keyboard focus where the news is (`notifier::answer_presses`). `remote_screens` starts what is
/// behind each window with the screen of another computer.
pub fn open_desk(cx: &mut App, to_core: Outbox, remote_screens: StartRemoteScreen) -> UiAdapters {
    saseon::init(cx);
    motion::follow_the_system(cx);
    let keys_outbox = to_core.clone();
    keymap::bind(cx, move |msg| keys_outbox.send(msg));
    let (adapters, from_core) = notifier::channel();
    saseon::open_window(desk_window_options(cx), cx, move |window, cx| {
        Theme::sync_system_appearance(theme::SCHEME, None, window, cx);
        place_what_is_told(cx);
        // The system closes a window too, from the task bar for one: that goes the way of every other Close.
        window.on_window_should_close(cx, |window, cx| {
            saseon::app::close(window, cx);
            false
        });
        let desk_outbox = to_core.clone();
        let desk = cx.new(|cx| DeskScreen::new(move |msg| desk_outbox.send(msg), window, cx));
        let notices = cx.new(|_| Notices::new());
        let pairing_outbox = to_core.clone();
        let pairing =
            cx.new(|cx| PairingScreen::new(move |msg| pairing_outbox.send(msg), window, cx));
        let root = cx.new(|cx| {
            report_focus(window, &to_core, cx);
            motion::read_again_on_return(window, cx);
            let places_outbox = to_core.clone();
            let places = cx.new(|cx| PlacesScreen::new(move |msg| places_outbox.send(msg), cx));
            let parts = Parts {
                desk,
                notices,
                pairing,
                places,
            };
            Root::new(parts, remote_screens, to_core, window, cx)
        });
        notifier::deliver(from_core, root.downgrade(), cx);
        notifier::answer_presses(window.window_handle(), root.downgrade(), cx);
        root
    })
    .detach();
    adapters
}

/// How high a toast floats over the window's bottom: the draft's `bottom-14`, over the footer.
const TOAST_LIFT: f32 = 56.;

/// What is told over the window covers none of its controls, as in the draft: a notice stands at the top right of the
/// panel, under the run button, and a toast over the footer.
fn place_what_is_told(cx: &mut App) {
    Theme::update(cx, |theme| {
        let margins = &mut theme.notification.margins;
        margins.top = TITLE_BAR_HEIGHT + px(TOOLBAR_HEIGHT + Space::Inset.px());
        margins.right = px(Space::Section.px());
        margins.bottom = px(TOAST_LIFT);
    });
}

/// Tells the core the window's focus now and each time it changes. Only the window knows it; the core decides what it
/// means for a notice.
fn report_focus(window: &mut Window, to_core: &Outbox, cx: &mut Context<Root>) {
    to_core.send(Msg::WindowFocus(focus(window.is_window_active())));

    let on_change = to_core.clone();
    cx.observe_window_activation(window, move |_, window, _| {
        on_change.send(Msg::WindowFocus(focus(window.is_window_active())));
    })
    .detach();

    // A closed window cannot show a notice, and the OS is not promised to say it went inactive before it closed.
    let on_close = to_core.clone();
    cx.on_release(move |_, _| on_close.send(Msg::WindowFocus(WindowFocus::Inactive)))
        .detach();
}

fn focus(active: bool) -> WindowFocus {
    if active {
        WindowFocus::Active
    } else {
        WindowFocus::Inactive
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::rc::Rc;
    use std::thread::{self, JoinHandle};

    use burrow_app::port::clock::Clock as _;
    use burrow_app::port::commands::Command;
    use burrow_app::port::notifier::Notifier;
    use burrow_app::port::presenter::Presenter;
    use burrow_app::port::transport::{
        ConnectionId, Direction, KeyExchange, Message, Peer, Trust, Typed, Verdict,
    };
    use burrow_app::{
        ComputerStatus, Connection, DiscoveryStatus, Inbox, ListeningStatus, OnDesk, Ports,
        Sharing, Snapshot, State, WindowNotice, mailbox, run,
    };
    use burrow_domain::{Arranger, Cell, ComputerKey, Notice, NoticeKind, OnShelf, PortNumber};
    use burrow_testkit::build::{
        at, computer, computer_with_fingerprint, fingerprint, id, ignored, nearby, pairing_code,
        placed, waiting,
    };
    use burrow_testkit::{
        FakeCommands, FakeInputCapture, FakeInputEmulation, ManualClock, MemoryFolder,
        NearbyNetwork, RecordingNotifier, RecordingPresenter, Wire, fake_discovery,
    };
    use saseon::{
        AnyWindowHandle, Bounds, ClipboardItem, Entity, InputEvent, KeyUpEvent, Keystroke,
        Modifiers, MouseButton, Pixels, SystemNotification, SystemNotificationResponse,
        TestAppContext, VisualTestContext, point, px,
    };
    use std::time::Duration;

    use super::*;
    use crate::app::closing::close_puts_away;
    use crate::app::notifier::UiPresenter;
    use crate::app::root::Root;

    /// The core on its own thread with a fake discovery, as in `burrow-app/tests/app/run.rs`, past its quiet start.
    struct CoreThread {
        network: NearbyNetwork,
        time: CoreTime,
        thread: JoinHandle<()>,
    }

    /// The time a running core knows.
    struct CoreTime {
        clock: ManualClock,
        commands: FakeCommands,
    }

    impl CoreTime {
        /// Lets three seconds pass once the core has heard everything sent to it so far. By then it tells who was found.
        fn pass(&self) {
            self.let_it_hear();
            self.clock.set(self.clock.now() + Duration::from_secs(3));
            self.let_it_hear();
        }

        /// The core answers a terminal after everything that was sent to it before.
        fn let_it_hear(&self) {
            let asked = self.commands.ask(Command::Key);
            let _ = self.commands.answer_to(asked);
        }
    }

    fn spawn_core(
        inbox: Inbox,
        presenter: Box<dyn Presenter>,
        notifier: Box<dyn Notifier>,
    ) -> CoreThread {
        let (discovery, network) = fake_discovery();
        let clock = ManualClock::default();
        let commands = FakeCommands::default();
        let ports = Ports {
            network: Box::new(burrow_testkit::FakeNetwork::default()),
            discovery: Box::new(discovery),
            transport: Box::new(Wire::new().join(fingerprint(1))),
            presenter,
            notifier,
            store: Box::new(MemoryFolder::at_home().open()),
            input_capture: Box::new(FakeInputCapture::new()),
            clipboard: Box::new(burrow_testkit::FakeClipboard::default()),
            updates: Box::new(burrow_testkit::FakeUpdates::default()),
            airdrop: Box::new(burrow_testkit::FakeAirDrop::default()),
            remote_desktop: Box::new(burrow_testkit::FakeRemoteDesktop::default()),
            shown_certificate: Box::new(burrow_testkit::FakeShownCertificate::default()),
            input_emulation: Box::new(FakeInputEmulation::new()),

            commands: Box::new(commands.clone()),

            remote: Box::new(burrow_testkit::SshNetwork::new().remote()),
            clock: Box::new(clock.clone()),
        };
        let thread = thread::spawn(move || {
            run(
                State::new(computer("studio", "studio-mac"), fingerprint(1)),
                ports,
                &inbox,
            );
        });
        network.wait_until_started();
        clock.set(at(60));
        CoreThread {
            network,
            time: CoreTime { clock, commands },
            thread,
        }
    }

    /// The core with both its screen ports recorded, so a test sees what the core decided.
    struct RunningCore {
        network: NearbyNetwork,
        time: CoreTime,
        presenter: RecordingPresenter,
        notifier: RecordingNotifier,
        thread: JoinHandle<()>,
    }

    fn start_core(inbox: Inbox) -> RunningCore {
        let presenter = RecordingPresenter::default();
        let notifier = RecordingNotifier::default();
        let CoreThread {
            network,
            time,
            thread,
        } = spawn_core(
            inbox,
            Box::new(presenter.clone()),
            Box::new(notifier.clone()),
        );
        RunningCore {
            network,
            time,
            presenter,
            notifier,
            thread,
        }
    }

    impl RunningCore {
        /// Quits the core and returns what it last showed and what it left to the OS.
        fn quit(self, to_core: &Outbox) -> (Snapshot, Vec<Notice>) {
            to_core.send(Msg::Quit);
            self.thread.join().expect("the core loop ends on Quit");
            let snapshot = self.presenter.last().expect("the core showed a snapshot");
            (snapshot, self.notifier.notices())
        }
    }

    fn found(id: &str, name: &str) -> Notice {
        Notice::of(NoticeKind::FoundNearby, computer(id, name))
    }

    fn shown_notice(snapshot: &Snapshot) -> Option<Notice> {
        snapshot.notice.as_ref().map(|shown| shown.notice.clone())
    }

    fn activate(cx: &mut TestAppContext) {
        the_desk_window(cx)
            .update(cx, |_, window, _| window.activate_window())
            .expect("the window is open");
        cx.run_until_parked();
    }

    fn snapshot_with(shelf: Vec<OnShelf>) -> Snapshot {
        Snapshot {
            this_computer: computer("this", "this-mac"),
            automatic_updates: burrow_app::AutomaticUpdates::default(),
            this_fingerprint: fingerprint(1),
            whereabouts: burrow_testkit::build::at_home(),
            places: vec![burrow_testkit::build::home()],
            suggested_mark: burrow_domain::Mark::Ears,
            tailscale: None,
            elsewhere: Vec::new(),
            // Just started: sharing is on before the core has a port.
            sharing: Sharing::On,
            desk: vec![OnDesk {
                computer: computer("this", "this-mac"),
                cell: Cell::MIDDLE,
                status: ComputerStatus::ThisComputer,
                round_trips: Vec::new(),
                disagreement: None,
                arranger: Arranger::ThisComputer,
                ssh_host: None,
                namesake: None,
            }],
            joins: Vec::new(),
            shelf,
            notice: None,
            toast: None,
            pairing: None,
            trusting: None,
            pairing_over_ssh: None,
            last_clipboard: None,
            discovery: DiscoveryStatus::Looking,
            listening: ListeningStatus::Off,
            connections: Vec::new(),
            key_exchange: None,
            input: burrow_app::InputStatus::Allowed,
            secure_desktop: None,
            airdrop_notice: false,
            in_control: burrow_app::InControl::Here,
        }
    }

    /// For a test that opens none: what the window is told goes nowhere.
    pub(crate) fn no_remote_screens() -> StartRemoteScreen {
        Rc::new(|_, _| mailbox().0)
    }

    /// The desk with no core behind it: the test is the core and presents each snapshot itself.
    fn the_desk(cx: &mut TestAppContext) -> (UiPresenter, VisualTestContext) {
        let (to_core, _inbox) = mailbox();
        let presenter = cx
            .update(|cx| open_desk(cx, to_core, no_remote_screens()))
            .presenter;
        cx.run_until_parked();
        let window = VisualTestContext::from_window(the_desk_window(cx), cx);
        (presenter, window)
    }

    /// The desk as the bin has it: the OS knows the app, and the test plays the core through the two adapters.
    fn the_desk_with_an_app_identity(cx: &mut TestAppContext) -> UiAdapters {
        let (to_core, _inbox) = mailbox();
        let adapters = cx.update(|cx| {
            cx.set_app_identity("io.github.bunny-holes.burrow", "Burrow");
            open_desk(cx, to_core, no_remote_screens())
        });
        cx.run_until_parked();
        put_the_desk_behind(cx);
        adapters
    }

    /// Where a banner is told and pressed from. On Windows saseon opens a window in front of the others, elsewhere the
    /// system decides, and none does in a test.
    fn put_the_desk_behind(cx: &mut TestAppContext) {
        VisualTestContext::from_window(the_desk_window(cx), cx).deactivate_window();
    }

    fn banner_for_found(id: &str, name: &str) -> SystemNotification {
        SystemNotification {
            tag: format!("found-nearby:{id}").into(),
            title: name.to_owned().into(),
            body: "Found nearby, waiting on the shelf.".into(),
            actions: Vec::new(),
        }
    }

    fn banner_titles(cx: &TestAppContext) -> Vec<String> {
        cx.shown_system_notifications()
            .iter()
            .map(|banner| banner.title.to_string())
            .collect()
    }

    fn snapshot_telling(number: u64, id: &str, name: &str, shelf: Vec<OnShelf>) -> Snapshot {
        snapshot_telling_news(number, found(id, name), shelf)
    }

    fn snapshot_telling_news(number: u64, notice: Notice, shelf: Vec<OnShelf>) -> Snapshot {
        Snapshot {
            notice: Some(WindowNotice { number, notice }),
            ..snapshot_with(shelf)
        }
    }

    fn news_of(kind: NoticeKind, id: &str, name: &str) -> Notice {
        Notice::of(kind, computer(id, name))
    }

    /// Lets `time` pass a little at a time, as a running app does: saseon's clock of the notifications ticks.
    fn pass(cx: &mut TestAppContext, time: Duration) {
        const STEP: Duration = Duration::from_millis(50);
        let mut left = time;
        while !left.is_zero() {
            let step = left.min(STEP);
            cx.executor().advance_clock(step);
            cx.run_until_parked();
            left -= step;
        }
    }

    fn secs(seconds: f32) -> Duration {
        Duration::from_secs_f32(seconds)
    }

    /// Long enough for a notice that was told to go to be gone, and for one that comes to stand in its place.
    fn let_it_go(cx: &mut TestAppContext) {
        pass(cx, ms(500));
    }

    /// Longer than saseon leaves a notification over the window.
    fn outlast_the_notice(cx: &mut TestAppContext) {
        pass(cx, secs(6.));
    }

    fn notice_bounds(window: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
        window.debug_bounds("toast")
    }

    fn press_the_notice(window: &mut VisualTestContext) {
        let center = notice_bounds(window).expect("the notice is drawn").center();
        window.simulate_click(center, Modifiers::none());
    }

    fn the_desk_window(cx: &TestAppContext) -> AnyWindowHandle {
        let windows = cx.windows();
        assert_eq!(windows.len(), 1, "one window is open");
        windows[0]
    }

    /// The desk window's root view, which stands under saseon's root.
    fn the_root(cx: &TestAppContext) -> Entity<Root> {
        let window = the_desk_window(cx);
        cx.read(|cx| saseon::window::view::<Root>(window, cx))
            .expect("the window shows the root view")
    }

    fn card_names(cx: &TestAppContext) -> Vec<String> {
        the_root(cx).read_with(cx, Root::card_names)
    }

    #[saseon::test]
    fn the_desk_window_opens_at_its_size(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);

        let size = window.update(|window, _| window.bounds().size);

        assert_eq!(size, DESK_SIZE);
    }

    fn row_bounds(window: &mut VisualTestContext, key: &'static str) -> Bounds<Pixels> {
        window
            .debug_bounds(key)
            .unwrap_or_else(|| panic!("the window draws {key}"))
    }

    /// The boxes of the window, whichever way round the system puts its keys on the title bar.
    const WINDOW_BOXES: [&str; 18] = [
        "window-toolbar",
        "toolbar-title-icon",
        "toolbar-title-name",
        "toolbar-fact-0",
        "toolbar-fact-1",
        "toolbar-fact-2",
        "toolbar-fact-3",
        "toolbar-fact-4",
        "toolbar-run",
        "window-tabs",
        "window-tabs-tab-0",
        "window-tabs-tab-0-mark",
        "window-tabs-tab-1",
        "window-tabs-tab-2",
        "window-panel",
        "window-footer",
        "debug-window",
        "app-version",
    ];

    #[saseon::test]
    fn the_rows_of_the_window_keep_their_boxes(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);

        insta::assert_snapshot!(saseon::test::boxes(&mut window, &WINDOW_BOXES));
    }

    #[saseon::test]
    fn the_footer_holds_the_debug_button_and_the_version(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);
        let footer = row_bounds(&mut window, "window-footer");

        let button = row_bounds(&mut window, "debug-window");

        assert!(
            button.left() - footer.left() >= px(saseon::window_border::WINDOW_CUT),
            "the button stands past the window's cut corner: {button:?} in {footer:?}"
        );
        let nodes = accessibility_nodes(&mut window);
        assert!(
            node_named(&nodes, "Button", "Debug window").is_some(),
            "the button is named"
        );
        let version = env!("CARGO_PKG_VERSION");
        assert!(nodes.iter().any(|node| node["aria"]["value"] == version));
    }

    /// The tree of the last frame, as GPUI dumps it for a screen reader's first look.
    fn accessibility_nodes(window: &mut VisualTestContext) -> Vec<serde_json::Value> {
        window.simulate_accessibility_activation();
        window.run_until_parked();
        let dump = window
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("GPUI dumps the tree");
        let tree: serde_json::Value = serde_json::from_str(&dump).expect("the dump is JSON");
        tree["nodes"]
            .as_object()
            .expect("the dump has nodes")
            .values()
            .cloned()
            .collect()
    }

    /// The node with this role and label, if the tree has one.
    fn node_named<'a>(
        nodes: &'a [serde_json::Value],
        role: &str,
        label: &str,
    ) -> Option<&'a serde_json::Value> {
        nodes
            .iter()
            .find(|node| node["aria"]["role"] == role && node["aria"]["label"] == label)
    }

    #[saseon::test]
    fn the_toolbar_is_stopped_until_the_core_shares(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);
        let nodes = accessibility_nodes(&mut window);

        assert!(
            node_named(&nodes, "Heading", "Desk").is_some_and(|node| node["aria"]["level"] == 1),
            "the page's name is the level 1 heading"
        );
        assert!(
            node_named(&nodes, "Status", "Stopped").is_some(),
            "a screen reader is told it is stopped"
        );
        for name in ["Connected", "In control", "Latency", "Port", "Key exchange"] {
            let fact = node_named(&nodes, "Label", name)
                .unwrap_or_else(|| panic!("{name} is in the tree"));
            assert_eq!(fact["aria"]["value"], "\u{2014}", "{name} has no value yet");
        }
        let start = node_named(&nodes, "Button", "Start").expect("the run button is in the tree");
        assert_eq!(start["aria"]["description"], "Hold to start");
        assert!(
            node_named(&nodes, "Button", "Stop").is_none(),
            "only one run button is drawn"
        );
    }

    /// This computer, listening on 24801, with these computers on the desk, each connected or out of reach as its pair
    /// says. The connections that stand are to the connected ones, and they agreed post-quantum keys.
    fn listening_snapshot(others: &[(&str, ComputerStatus)]) -> Snapshot {
        // The cells beside this computer's, which is in the middle.
        const COLUMNS: [u8; 4] = [1, 3, 0, 4];
        let mut desk = vec![OnDesk {
            computer: computer("this", "this-mac"),
            cell: Cell::MIDDLE,
            status: ComputerStatus::ThisComputer,
            round_trips: Vec::new(),
            disagreement: None,
            arranger: Arranger::ThisComputer,
            ssh_host: None,
            namesake: None,
        }];
        let mut connections = Vec::new();
        for (n, ((name, status), column)) in (2..).zip(others.iter().zip(COLUMNS)) {
            desk.push(OnDesk {
                computer: computer(name, name),
                cell: Cell::new(column, 1).expect("a test cell is on the desk"),
                status: *status,
                round_trips: Vec::new(),
                disagreement: None,
                arranger: Arranger::ThisComputer,
                ssh_host: None,
                namesake: None,
            });
            if *status == ComputerStatus::Connected {
                connections.push(Connection {
                    remote_desktop: burrow_app::RemoteDesktopThere::NotSaid,
                    remote_desktop_certificate: burrow_app::CertificateThere::NotAsked,
                    input: burrow_app::InputStatus::Allowed,
                    peer: Peer {
                        fingerprint: fingerprint(n),
                        key_exchange: KeyExchange::PostQuantum,
                        code: pairing_code(482_913),
                    },
                    address: "192.168.0.40:24800"
                        .parse()
                        .expect("a test address is an IP and a port"),
                });
            }
        }
        Snapshot {
            desk,
            listening: ListeningStatus::On(PortNumber::new(24801).expect("a test port is not 0")),
            key_exchange: (!connections.is_empty()).then_some(KeyExchange::PostQuantum),
            connections,
            ..snapshot_with(Vec::new())
        }
    }

    /// The desk-pc connected and the thinkpad out of reach.
    fn one_of_two_connected() -> Snapshot {
        listening_snapshot(&[
            ("desk-pc", ComputerStatus::Connected),
            ("thinkpad", ComputerStatus::Offline),
        ])
    }

    #[saseon::test]
    fn the_return_keys_stay_until_control_comes_back(cx: &mut TestAppContext) {
        use burrow_app::InControl;
        let (mut presenter, mut window) = the_desk_that_says_it_closed(cx);
        let desk = the_desk_window(cx);
        window.simulate_keystrokes(CLOSE);
        assert!(desk_closed(cx));
        window.deactivate_window();
        let mut snapshot = one_of_two_connected();
        snapshot.in_control = InControl::Sending {
            to: "desk-pc".into(),
        };
        presenter.present(snapshot.clone());
        cx.run_until_parked();
        let popup = cx
            .windows()
            .into_iter()
            .find(|&w| w != desk)
            .expect("a separate window");
        let mut hint = VisualTestContext::from_window(popup, cx);
        let keys = crate::shared::text::GIVE_BACK.join(" + ");
        assert!(node_named(&accessibility_nodes(&mut hint), "Label", &keys).is_some());
        presenter.present(snapshot);
        outlast_the_notice(cx);
        assert_eq!(cx.windows().len(), 2);
        assert!(cx.windows().contains(&popup));
        presenter.present(one_of_two_connected());
        cx.run_until_parked();
        assert_eq!(cx.windows(), [desk]);
    }

    #[saseon::test]
    fn a_listening_core_shows_its_facts_in_the_toolbar(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);

        presenter.present(one_of_two_connected());
        cx.run_until_parked();
        let nodes = accessibility_nodes(&mut window);

        assert!(
            node_named(&nodes, "Status", "At Home. Sharing with 1 of 2").is_some(),
            "a screen reader is told it is sharing"
        );
        for (name, value) in [
            ("Connected", "1/2"),
            ("In control", "\u{2014}"),
            ("Latency", "\u{2014}"),
            ("Port", "24801"),
            ("Key exchange", "ML-KEM"),
        ] {
            let fact = node_named(&nodes, "Label", name)
                .unwrap_or_else(|| panic!("{name} is in the tree"));
            assert_eq!(fact["aria"]["value"], value, "{name}");
        }
        let stop = node_named(&nodes, "Button", "Stop").expect("the run button says Stop");
        assert_eq!(stop["aria"]["description"], "Hold to stop");
        assert!(
            node_named(&nodes, "Button", "Start").is_none(),
            "only one run button is drawn"
        );
    }

    #[saseon::test]
    fn a_core_that_stopped_shows_stopped_in_the_toolbar(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        let mut stopped = listening_snapshot(&[
            ("desk-pc", ComputerStatus::Offline),
            ("thinkpad", ComputerStatus::Offline),
        ]);
        stopped.sharing = Sharing::Stopped;
        stopped.listening = ListeningStatus::Off;

        presenter.present(stopped);
        cx.run_until_parked();
        let nodes = accessibility_nodes(&mut window);

        assert!(
            node_named(&nodes, "Status", "Stopped").is_some(),
            "a screen reader is told it is stopped"
        );
        for (name, value) in [("Connected", "0/2"), ("Port", "\u{2014}")] {
            let fact = node_named(&nodes, "Label", name)
                .unwrap_or_else(|| panic!("{name} is in the tree"));
            assert_eq!(fact["aria"]["value"], value, "{name}");
        }
        let start = node_named(&nodes, "Button", "Start").expect("the run button says Start");
        assert_eq!(start["aria"]["description"], "Hold to start");
        assert!(
            node_named(&nodes, "Button", "Stop").is_none(),
            "only one run button is drawn"
        );
    }

    #[saseon::test]
    fn a_measured_round_trip_shows_in_the_toolbar_and_the_debug_window(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        let mut snapshot = listening_snapshot(&[("desk-pc", ComputerStatus::Connected)]);
        snapshot.desk[1].round_trips = vec![Duration::from_millis(5), Duration::from_millis(3)];

        presenter.present(snapshot);
        cx.run_until_parked();
        press_button(&mut window, "debug-window");

        let nodes = accessibility_nodes(&mut window);
        let latency = node_named(&nodes, "Label", "Latency").expect("Latency is in the tree");
        assert_eq!(latency["aria"]["value"], "3 ms");
        let mut debug = VisualTestContext::from_window(the_debug_window(cx), cx);
        let nodes = accessibility_nodes(&mut debug);
        assert!(
            node_named(&nodes, "ListItem", "desk-pc 3 ms").is_some(),
            "the debug window lists the computer with its round trip"
        );
    }

    fn tab_named<'a>(nodes: &'a [serde_json::Value], name: &str) -> &'a serde_json::Value {
        node_named(nodes, "Tab", name).unwrap_or_else(|| panic!("the tree has the {name} tab"))
    }

    fn tab_is_selected(nodes: &[serde_json::Value], name: &str) -> bool {
        tab_named(nodes, name)["aria"]["selected"] == true
    }

    /// What a test finds the tab of `page` by.
    fn tab_key(page: Page) -> &'static str {
        match page {
            Page::Desk => "window-tabs-tab-0",
            Page::Settings => "window-tabs-tab-1",
            Page::Log => "window-tabs-tab-2",
        }
    }

    fn press_tab(window: &mut VisualTestContext, page: Page) {
        press_button(window, tab_key(page));
    }

    #[saseon::test]
    fn the_desk_page_is_open_at_first(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);
        let nodes = accessibility_nodes(&mut window);

        let strip =
            node_named(&nodes, "TabList", "Sections").expect("the tab strip is in the tree");
        assert_eq!(strip["aria"]["orientation"], "Vertical");
        assert!(tab_is_selected(&nodes, "Desk"), "the Desk tab is open");
        assert!(!tab_is_selected(&nodes, "Settings"));
        assert!(!tab_is_selected(&nodes, "Log"));
        assert!(
            node_named(&nodes, "TabPanel", "Desk").is_some(),
            "the panel is the Desk's"
        );
        assert!(
            node_named(&nodes, "TabPanel", "Settings").is_none(),
            "only the open page's panel is drawn"
        );
    }

    #[saseon::test]
    fn pressing_a_tab_opens_its_page(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);

        press_tab(&mut window, Page::Settings);

        let nodes = accessibility_nodes(&mut window);
        assert!(node_named(&nodes, "Heading", "Settings").is_some());
        assert!(tab_is_selected(&nodes, "Settings"));
        assert!(!tab_is_selected(&nodes, "Desk"));
        assert!(node_named(&nodes, "TabPanel", "Settings").is_some());
        assert_eq!(window.debug_bounds("shelf"), None, "the desk is not drawn");

        press_tab(&mut window, Page::Desk);

        let nodes = accessibility_nodes(&mut window);
        assert!(node_named(&nodes, "Heading", "Desk").is_some());
        assert!(tab_is_selected(&nodes, "Desk"));
        assert!(window.debug_bounds("shelf").is_some(), "the desk is back");
    }

    #[saseon::test]
    fn automatic_updates_can_be_turned_off_from_settings(cx: &mut TestAppContext) {
        use saseon::test::TestWindowExt as _;

        let (to_core, core, mut presenter, mut window) = the_desk_over_a_sharing_core(cx);
        press_tab(&mut window, Page::Settings);
        let switch = |window: &mut VisualTestContext| {
            window.update(|window, _| window.find("settings-automatic-updates").checked())
        };
        assert_eq!(switch(&mut window), Some(true));
        window.update(|window, cx| window.click("settings-automatic-updates", cx));
        window.run_until_parked();
        let off = core
            .presenter
            .wait_for("automatic updates off", |s| !s.automatic_updates.enabled);
        presenter.present(off);
        cx.run_until_parked();
        assert_eq!(switch(&mut window), Some(false));
        core.quit(&to_core);
    }

    #[saseon::test]
    fn the_settings_tab_shows_the_settings_page_inside_the_panel_padding(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);

        press_tab(&mut window, Page::Settings);

        let panel = row_bounds(&mut window, "window-panel");
        let settings = row_bounds(&mut window, "settings");
        assert_eq!(settings.origin, panel.origin + point(px(24.), px(24.)));
        assert_eq!(window.debug_bounds("shelf"), None, "the desk is not drawn");
    }

    #[saseon::test]
    fn the_log_tab_shows_the_log_page_inside_the_panel_padding(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);

        press_tab(&mut window, Page::Log);

        let panel = row_bounds(&mut window, "window-panel");
        let log = row_bounds(&mut window, "log");
        assert_eq!(log.origin, panel.origin + point(px(24.), px(24.)));
        assert_eq!(window.debug_bounds("shelf"), None, "the desk is not drawn");
    }

    #[saseon::test]
    fn switching_pages_keeps_the_window_still(cx: &mut TestAppContext) {
        const STILL: [&str; 14] = [
            "window-toolbar",
            "toolbar-title-icon",
            "toolbar-fact-0",
            "toolbar-fact-1",
            "toolbar-fact-2",
            "toolbar-fact-3",
            "toolbar-fact-4",
            "toolbar-run",
            "window-tabs",
            "window-tabs-tab-0",
            "window-tabs-tab-1",
            "window-tabs-tab-2",
            "window-panel",
            "window-footer",
        ];
        let (_presenter, mut window) = the_desk(cx);
        let boxes = |window: &mut VisualTestContext| STILL.map(|key| row_bounds(window, key));
        let at_first = boxes(&mut window);

        for page in [Page::Settings, Page::Log, Page::Desk] {
            press_tab(&mut window, page);
            assert_eq!(boxes(&mut window), at_first, "after opening {page:?}");
        }
    }

    #[saseon::test]
    fn hovering_a_fact_shows_its_name_under_it(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);
        let fact = row_bounds(&mut window, "toolbar-fact-2");
        assert_eq!(
            window.debug_bounds("tip"),
            None,
            "no tip before the pointer comes"
        );

        window.simulate_mouse_move(fact.center(), None, Modifiers::none());
        window.run_until_parked();
        pass(cx, Duration::from_millis(300));

        let tip = window.debug_bounds("tip").expect("the tip is drawn");
        assert!(
            (f32::from(tip.top() - fact.bottom()) - 6.).abs() <= 0.5,
            "6px under the fact: {tip:?} under {fact:?}"
        );

        let panel = row_bounds(&mut window, "window-panel");
        window.simulate_mouse_move(
            point(panel.left() + px(235.), panel.top() + px(378.)),
            None,
            Modifiers::none(),
        );
        window.run_until_parked();
        assert_eq!(
            window.debug_bounds("tip"),
            None,
            "the tip goes with the pointer"
        );
    }

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    /// The desk over a core that shares, as the bin has it: the window tells the core, and the test shows the window
    /// what the core decided, as the presenter would. The window has been shown the core's first snapshot.
    fn the_desk_over_a_sharing_core(
        cx: &mut TestAppContext,
    ) -> (Outbox, RunningCore, UiPresenter, VisualTestContext) {
        let (to_core, inbox) = mailbox();
        let core = start_core(inbox);
        let mut ui = cx.update(|cx| open_desk(cx, to_core.clone(), no_remote_screens()));
        cx.run_until_parked();
        let window = VisualTestContext::from_window(the_desk_window(cx), cx);
        let first = core
            .presenter
            .wait_for("the core sharing at home", |snapshot| {
                snapshot.sharing == Sharing::On
                    && snapshot.whereabouts == burrow_testkit::build::at_home()
            });
        ui.presenter.present(first);
        cx.run_until_parked();
        (to_core, core, ui.presenter, window)
    }

    /// Shows the window the first snapshot the core gave after `seen` that has `sharing`.
    fn show_the_core_sharing(
        cx: &mut TestAppContext,
        (core, presenter): (&RunningCore, &mut UiPresenter),
        seen: usize,
        sharing: Sharing,
    ) {
        let snapshot = core
            .presenter
            .wait_for_after(seen, "the core's decision", |snapshot| {
                snapshot.sharing == sharing
            });
        presenter.present(snapshot);
        cx.run_until_parked();
    }

    fn status_says(window: &mut VisualTestContext, said: &str) -> bool {
        let nodes = accessibility_nodes(window);
        node_named(&nodes, "Status", said).is_some()
    }

    fn run_button_center(window: &mut VisualTestContext) -> saseon::Point<Pixels> {
        row_bounds(window, "toolbar-run").center()
    }

    /// Presses the run button with the pointer, keeps it down for `time`, and lets go.
    fn hold_the_run_button(
        cx: &mut TestAppContext,
        window: &mut VisualTestContext,
        time: Duration,
    ) {
        let center = run_button_center(window);
        window.simulate_mouse_move(center, None, Modifiers::none());
        window.simulate_mouse_down(center, MouseButton::Left, Modifiers::none());
        pass(cx, time);
        window.simulate_mouse_up(center, MouseButton::Left, Modifiers::none());
    }

    /// Presses `key` on the focused run button, keeps it down for `time`, and lets go.
    fn hold_the_run_button_with(
        cx: &mut TestAppContext,
        window: &mut VisualTestContext,
        key: &'static str,
        time: Duration,
    ) {
        press_keys(cx, window, key);
        pass(cx, time);
        release_key(cx, window, key);
    }

    /// The boxes of the toolbar that must stay where they are while the run button flips.
    fn toolbar_boxes(window: &mut VisualTestContext) -> Vec<Bounds<Pixels>> {
        [
            "toolbar-title-icon",
            "toolbar-fact-0",
            "toolbar-fact-1",
            "toolbar-fact-2",
            "toolbar-fact-3",
            "toolbar-fact-4",
            "toolbar-run",
        ]
        .map(|key| row_bounds(window, key))
        .to_vec()
    }

    #[saseon::test]
    fn holding_stop_stops_sharing_and_holding_start_starts_it(cx: &mut TestAppContext) {
        let (to_core, core, mut presenter, mut window) = the_desk_over_a_sharing_core(cx);
        let before = toolbar_boxes(&mut window);
        assert!(status_says(&mut window, "At Home. Sharing with 0 of 0"));

        let seen = core.presenter.count();
        hold_the_run_button(cx, &mut window, ms(900));
        show_the_core_sharing(cx, (&core, &mut presenter), seen, Sharing::Stopped);

        assert!(status_says(&mut window, "Stopped"));
        assert_eq!(
            toolbar_boxes(&mut window),
            before,
            "the toolbar stays still"
        );

        let seen = core.presenter.count();
        hold_the_run_button(cx, &mut window, ms(900));
        show_the_core_sharing(cx, (&core, &mut presenter), seen, Sharing::On);

        assert!(status_says(&mut window, "At Home. Sharing with 0 of 0"));
        assert_eq!(
            toolbar_boxes(&mut window),
            before,
            "the toolbar stays still"
        );
        let (snapshot, _) = core.quit(&to_core);
        assert_eq!(snapshot.sharing, Sharing::On);
    }

    #[saseon::test]
    fn a_short_press_on_stop_does_not_stop_and_says_to_keep_holding(cx: &mut TestAppContext) {
        let (to_core, core, _presenter, mut window) = the_desk_over_a_sharing_core(cx);
        let before = toolbar_boxes(&mut window);

        hold_the_run_button(cx, &mut window, ms(200));

        assert!(status_says(&mut window, "Keep holding to stop"));
        assert_eq!(
            toolbar_boxes(&mut window),
            before,
            "the toolbar stays still"
        );
        let (snapshot, _) = core.quit(&to_core);
        assert_eq!(snapshot.sharing, Sharing::On, "the core kept sharing");
    }

    #[saseon::test]
    fn a_short_press_on_start_says_to_keep_holding_to_start(cx: &mut TestAppContext) {
        let (to_core, core, mut presenter, mut window) = the_desk_over_a_sharing_core(cx);
        let seen = core.presenter.count();
        to_core.send(Msg::StopSharing);
        show_the_core_sharing(cx, (&core, &mut presenter), seen, Sharing::Stopped);
        assert!(status_says(&mut window, "Stopped"));

        hold_the_run_button(cx, &mut window, ms(200));

        assert!(status_says(&mut window, "Keep holding to start"));
        let (snapshot, _) = core.quit(&to_core);
        assert_eq!(
            snapshot.sharing,
            Sharing::Stopped,
            "the core stayed stopped"
        );
    }

    #[saseon::test]
    fn holding_space_and_enter_on_the_focused_button_flips_sharing(cx: &mut TestAppContext) {
        let (to_core, core, mut presenter, mut window) = the_desk_over_a_sharing_core(cx);
        activate(cx);
        tab_to(cx, &mut window, "Stop");

        let seen = core.presenter.count();
        hold_the_run_button_with(cx, &mut window, "space", ms(900));
        show_the_core_sharing(cx, (&core, &mut presenter), seen, Sharing::Stopped);
        assert!(status_says(&mut window, "Stopped"));

        let seen = core.presenter.count();
        hold_the_run_button_with(cx, &mut window, "enter", ms(900));
        show_the_core_sharing(cx, (&core, &mut presenter), seen, Sharing::On);
        assert!(status_says(&mut window, "At Home. Sharing with 0 of 0"));
        core.quit(&to_core);
    }

    #[saseon::test]
    fn the_run_button_keeps_the_focus_when_it_flips(cx: &mut TestAppContext) {
        let (to_core, core, mut presenter, mut window) = the_desk_over_a_sharing_core(cx);
        activate(cx);
        tab_to(cx, &mut window, "Stop");

        let seen = core.presenter.count();
        hold_the_run_button_with(cx, &mut window, "space", ms(900));
        show_the_core_sharing(cx, (&core, &mut presenter), seen, Sharing::Stopped);

        assert_eq!(focused(&mut window).as_deref(), Some("Start"));
        core.quit(&to_core);
    }

    #[saseon::test]
    fn the_title_and_controls_follow_the_system_order(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);
        let logo = row_bounds(&mut window, "title-bar-logo");
        let close = row_bounds(&mut window, "window-bar-close");
        let minimize = row_bounds(&mut window, "window-bar-minimize");
        let zoom = row_bounds(&mut window, "window-bar-zoom");
        let order = if cfg!(target_os = "macos") {
            [close, minimize, zoom, logo]
        } else {
            [logo, minimize, zoom, close]
        };

        assert_eq!(logo.size, size(px(20.), px(20.)));
        for pair in order.windows(2) {
            assert!(pair[0].right() <= pair[1].left(), "{order:?}");
        }
        for item in order {
            assert!(
                item.top() >= px(0.) && item.bottom() <= px(40.),
                "{item:?} is in the title bar"
            );
        }
    }

    #[saseon::test]
    fn each_window_control_shows_its_tip_without_moving_the_title(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);
        let logo = row_bounds(&mut window, "title-bar-logo");
        for key in ["window-bar-close", "window-bar-minimize", "window-bar-zoom"] {
            let ring = row_bounds(&mut window, key);
            window.simulate_mouse_move(ring.center(), None, Modifiers::none());
            window.run_until_parked();
            pass(cx, Duration::from_millis(300));

            let tip = row_bounds(&mut window, "tip");
            assert!(tip.top() > ring.bottom(), "{key} shows its tip below");
            assert!(
                f32::from(tip.center().x - ring.center().x).abs() <= 0.5,
                "{key}"
            );
            assert_eq!(row_bounds(&mut window, "title-bar-logo"), logo);
        }

        window.simulate_mouse_move(logo.center(), None, Modifiers::none());
        window.run_until_parked();
        assert_eq!(window.debug_bounds("tip"), None);
    }

    #[saseon::test]
    fn pressing_close_ends_the_core(cx: &mut TestAppContext) {
        let (to_core, inbox) = mailbox();
        let core = start_core(inbox);
        let _ui = cx.update(|cx| open_desk(cx, to_core, no_remote_screens()));
        cx.run_until_parked();
        let mut window = VisualTestContext::from_window(the_desk_window(cx), cx);
        let close = row_bounds(&mut window, "window-bar-close");

        window.simulate_click(close.center(), Modifiers::none());

        // Nothing else sends Quit, so the join returns only if Close did.
        core.thread
            .join()
            .expect("the core loop ends when Close is pressed");
    }

    #[saseon::test]
    fn pressing_close_with_a_way_back_puts_the_window_away_and_the_core_goes_on(
        cx: &mut TestAppContext,
    ) {
        struct PutAway;
        impl saseon::Global for PutAway {}

        let (to_core, inbox) = mailbox();
        let core = start_core(inbox);
        let _ui = cx.update(|cx| {
            let ui = open_desk(cx, to_core.clone(), no_remote_screens());
            close_puts_away(cx, |cx| cx.set_global(PutAway));
            ui
        });
        cx.run_until_parked();
        put_the_desk_behind(cx);
        let mut window = VisualTestContext::from_window(the_desk_window(cx), cx);
        let close = row_bounds(&mut window, "window-bar-close");

        window.simulate_click(close.center(), Modifiers::none());

        assert!(cx.update(|cx| cx.has_global::<PutAway>()));
        assert_eq!(cx.windows().len(), 1, "the window is kept to come back");
        // The core still hears the network, which it would not after Quit.
        core.network.hear(&nearby("air", "air-13"));
        core.time.pass();
        let (_, left_to_the_os) = core.quit(&to_core);
        assert_eq!(left_to_the_os, [found("air", "air-13")]);
    }

    /// The desk with the core's first snapshot shown: this computer alone, in the middle of the board.
    fn the_desk_with_this_computer(cx: &mut TestAppContext) -> VisualTestContext {
        let (mut presenter, window) = the_desk(cx);
        presenter.present(snapshot_with(Vec::new()));
        cx.run_until_parked();
        window
    }

    /// The board over the shelf, and the inspector beside them.
    #[saseon::test]
    fn the_parts_of_the_desk_keep_their_boxes(cx: &mut TestAppContext) {
        let mut window = the_desk_with_pi_on_the_shelf(cx);

        insta::assert_snapshot!(saseon::test::boxes(
            &mut window,
            &[
                "window-panel",
                "board",
                "board-card-this",
                "shelf",
                "shelf-card-pi",
                "shelf-ignore-pi",
                "shelf-place-pi",
                "inspector",
            ]
        ));
    }

    /// A desk whose shelf holds pi-zero alone, with this computer on the board.
    fn the_desk_with_pi_on_the_shelf(cx: &mut TestAppContext) -> VisualTestContext {
        let (mut presenter, window) = the_desk(cx);
        presenter.present(snapshot_with(vec![waiting("pi", "pi-zero")]));
        cx.run_until_parked();
        window
    }

    #[saseon::test]
    fn a_waiting_computer_has_ignore_and_place_under_it(cx: &mut TestAppContext) {
        let mut window = the_desk_with_pi_on_the_shelf(cx);

        let nodes = accessibility_nodes(&mut window);

        assert!(node_named(&nodes, "Button", "Ignore pi-zero").is_some());
        assert!(node_named(&nodes, "Button", "Place pi-zero").is_some());
    }

    #[saseon::test]
    fn the_shelf_says_how_many_wait(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        presenter.present(snapshot_with(vec![
            waiting("pi", "pi-zero"),
            ignored("kiosk", "kiosk-02"),
        ]));
        cx.run_until_parked();

        let nodes = accessibility_nodes(&mut window);

        let shelf = node_named(&nodes, "Region", "Found nearby")
            .expect("the shelf is a region named for what it holds");
        assert_eq!(shelf["aria"]["description"], "1 waiting");
    }

    #[saseon::test]
    fn the_board_card_and_the_inspector_name_this_computer(cx: &mut TestAppContext) {
        let mut window = the_desk_with_this_computer(cx);

        let nodes = accessibility_nodes(&mut window);

        let card = node_named(&nodes, "Button", "this-mac, column C, row 2, this computer")
            .expect("the board card is a button in the tree");
        assert_eq!(card["aria"]["toggled"], "True", "this computer is chosen");
        assert!(
            node_named(&nodes, "Heading", "this-mac").is_some(),
            "the inspector's name is a heading"
        );
        assert!(
            node_named(&nodes, "Label", "macOS, \u{2014}").is_some(),
            "the inspector says the system and that it has no address"
        );
        assert!(
            node_named(&nodes, "Label", "Encryption: \u{2014}").is_some(),
            "no link is secured"
        );
        assert!(node_named(&nodes, "Button", "Remove from layout").is_some());
    }

    #[saseon::test]
    fn the_inspector_waits_for_the_first_snapshot(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);

        assert!(window.debug_bounds("board").is_some(), "the board is drawn");
        assert_eq!(
            window.debug_bounds("inspector"),
            None,
            "there is nobody to describe, and no name is made up"
        );
        assert_eq!(window.debug_bounds("board-card-this"), None);
    }

    #[saseon::test]
    fn opening_the_desk_shows_what_the_core_presents(cx: &mut TestAppContext) {
        let (to_core, _inbox) = mailbox();
        let mut presenter = cx
            .update(|cx| open_desk(cx, to_core, no_remote_screens()))
            .presenter;
        cx.run_until_parked();
        assert_eq!(card_names(cx), Vec::<String>::new());

        presenter.present(snapshot_with(vec![
            waiting("air", "air-13"),
            waiting("pi", "pi-zero"),
        ]));
        cx.run_until_parked();

        assert_eq!(card_names(cx), ["air-13", "pi-zero"]);
        let mut window = VisualTestContext::from_window(the_desk_window(cx), cx);
        assert!(window.debug_bounds("shelf-card-air").is_some());
        assert!(window.debug_bounds("shelf-card-pi").is_some());
    }

    #[saseon::test]
    fn only_the_latest_snapshot_is_shown(cx: &mut TestAppContext) {
        let (to_core, _inbox) = mailbox();
        let mut presenter = cx
            .update(|cx| open_desk(cx, to_core, no_remote_screens()))
            .presenter;
        cx.run_until_parked();

        presenter.present(snapshot_with(vec![waiting("air", "air-13")]));
        presenter.present(snapshot_with(vec![
            waiting("air", "air-13"),
            waiting("pi", "pi-zero"),
        ]));
        presenter.present(snapshot_with(vec![waiting("pi", "pi-zero")]));
        cx.run_until_parked();

        assert_eq!(card_names(cx), ["pi-zero"]);
    }

    #[saseon::test]
    fn a_closed_window_does_not_stop_the_core(cx: &mut TestAppContext) {
        let (to_core, _inbox) = mailbox();
        let mut presenter = cx
            .update(|cx| open_desk(cx, to_core, no_remote_screens()))
            .presenter;
        cx.run_until_parked();
        the_desk_window(cx)
            .update(cx, |_, window, _| window.remove_window())
            .expect("the window is open");
        cx.run_until_parked();

        // The task outlives the window, so it finds no desk for a snapshot and drops it; the sender never fails.
        presenter.present(snapshot_with(vec![waiting("air", "air-13")]));
        cx.run_until_parked();
        presenter.present(snapshot_with(vec![waiting("pi", "pi-zero")]));
        cx.run_until_parked();

        assert_eq!(cx.windows(), vec![]);
    }

    #[saseon::test]
    fn a_notice_for_the_os_becomes_a_banner_with_the_name_and_one_line(cx: &mut TestAppContext) {
        let mut ui = the_desk_with_an_app_identity(cx);

        ui.notifier.notify(&found("pi", "pi-zero"));
        cx.run_until_parked();

        assert_eq!(
            cx.shown_system_notifications(),
            [banner_for_found("pi", "pi-zero")]
        );
    }

    #[saseon::test]
    fn banners_still_go_out_after_the_window_closes(cx: &mut TestAppContext) {
        let mut ui = the_desk_with_an_app_identity(cx);
        the_desk_window(cx)
            .update(cx, |_, window, _| window.remove_window())
            .expect("the window is open");
        cx.run_until_parked();

        ui.notifier.notify(&found("air", "air-13"));
        cx.run_until_parked();

        assert_eq!(
            cx.shown_system_notifications(),
            [banner_for_found("air", "air-13")]
        );
    }

    #[saseon::test]
    fn every_notice_goes_out_even_when_snapshots_are_skipped(cx: &mut TestAppContext) {
        let mut ui = the_desk_with_an_app_identity(cx);

        ui.presenter
            .present(snapshot_with(vec![waiting("air", "air-13")]));
        ui.notifier.notify(&found("air", "air-13"));
        ui.presenter
            .present(snapshot_with(vec![waiting("pi", "pi-zero")]));
        ui.notifier.notify(&found("pi", "pi-zero"));
        cx.run_until_parked();

        assert_eq!(banner_titles(cx), ["air-13", "pi-zero"]);
        assert_eq!(card_names(cx), ["pi-zero"]);
    }

    #[saseon::test]
    fn the_core_and_the_window_together(cx: &mut TestAppContext) {
        let (to_core, inbox) = mailbox();
        let ui = cx.update(|cx| {
            cx.set_app_identity("io.github.bunny-holes.burrow", "Burrow");
            open_desk(cx, to_core.clone(), no_remote_screens())
        });
        cx.run_until_parked();
        put_the_desk_behind(cx);
        // The core thread wakes the window's task through the channel, which the test scheduler takes for chaos unless
        // told that threads other than the test's take part.
        cx.executor().allow_parking();
        let core = spawn_core(inbox, Box::new(ui.presenter), Box::new(ui.notifier));

        core.network.hear(&nearby("pi", "pi-zero"));
        core.time.pass();
        to_core.send(Msg::Quit);
        core.thread.join().expect("the core loop ends on Quit");
        cx.run_until_parked();

        assert_eq!(
            cx.shown_system_notifications(),
            [banner_for_found("pi", "pi-zero")]
        );
        assert_eq!(card_names(cx), ["pi-zero"]);
    }

    #[saseon::test]
    fn a_found_computer_is_told_in_the_window_while_it_is_active_and_by_the_os_when_not(
        cx: &mut TestAppContext,
    ) {
        let (to_core, inbox) = mailbox();
        let core = start_core(inbox);
        let _ui = cx.update(|cx| open_desk(cx, to_core.clone(), no_remote_screens()));
        cx.run_until_parked();
        activate(cx);

        core.network.hear(&nearby("air", "air-13"));
        core.time.pass();
        let mut window = VisualTestContext::from_window(the_desk_window(cx), cx);
        window.deactivate_window();
        core.network.hear(&nearby("pi", "pi-zero"));
        core.time.pass();
        let (snapshot, left_to_the_os) = core.quit(&to_core);

        assert_eq!(shown_notice(&snapshot), Some(found("air", "air-13")));
        assert_eq!(left_to_the_os, [found("pi", "pi-zero")]);
    }

    #[saseon::test]
    fn a_closed_window_leaves_notices_to_the_os(cx: &mut TestAppContext) {
        let (to_core, inbox) = mailbox();
        let core = start_core(inbox);
        let _ui = cx.update(|cx| open_desk(cx, to_core.clone(), no_remote_screens()));
        cx.run_until_parked();
        activate(cx);
        the_desk_window(cx)
            .update(cx, |_, window, _| window.remove_window())
            .expect("the window is open");
        cx.run_until_parked();

        core.network.hear(&nearby("air", "air-13"));
        core.time.pass();
        let (snapshot, left_to_the_os) = core.quit(&to_core);

        assert_eq!(shown_notice(&snapshot), None);
        assert_eq!(left_to_the_os, [found("air", "air-13")]);
    }

    #[saseon::test]
    fn a_notice_shows_at_the_top_right_of_the_panel_and_goes_by_itself(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        assert_eq!(notice_bounds(&mut window), None);

        presenter.present(snapshot_telling(1, "air", "air-13", Vec::new()));
        cx.run_until_parked();
        let_it_go(cx);

        assert!(notice_at_the_panels_top_right(&mut window));
        outlast_the_notice(cx);
        assert_eq!(notice_bounds(&mut window), None);
    }

    #[saseon::test]
    fn the_same_news_again_shows_again(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        presenter.present(snapshot_telling(1, "air", "air-13", Vec::new()));
        cx.run_until_parked();
        outlast_the_notice(cx);
        assert_eq!(notice_bounds(&mut window), None);

        presenter.present(snapshot_telling(2, "air", "air-13", Vec::new()));
        cx.run_until_parked();

        assert!(notice_bounds(&mut window).is_some());
    }

    #[saseon::test]
    fn a_snapshot_with_the_same_notice_does_not_start_it_over(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        presenter.present(snapshot_telling(1, "air", "air-13", Vec::new()));
        cx.run_until_parked();
        pass(cx, secs(3.));

        presenter.present(snapshot_telling(
            1,
            "air",
            "air-13",
            vec![waiting("air", "air-13")],
        ));
        cx.run_until_parked();
        assert!(
            window.debug_bounds("shelf-card-air").is_some(),
            "the shelf did change"
        );
        pass(cx, secs(3.));

        assert_eq!(notice_bounds(&mut window), None);
    }

    /// On Windows the core can end and another start behind the same window, and each counts its notices from one.
    #[saseon::test]
    fn the_first_notice_of_the_next_core_shows(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        presenter.present(snapshot_telling(1, "a", "air-13", vec![]));
        cx.run_until_parked();
        pass(cx, Duration::from_secs(10));
        assert_eq!(notice_bounds(&mut window), None);

        presenter.present(snapshot_telling(1, "a", "air-13", vec![]).without_core());
        cx.run_until_parked();
        assert_eq!(notice_bounds(&mut window), None);
        presenter.present(snapshot_telling(1, "b", "mini", vec![]));
        cx.run_until_parked();

        assert!(notice_bounds(&mut window).is_some());
    }

    #[saseon::test]
    fn the_window_that_says_why_takes_the_desks_place(cx: &mut TestAppContext) {
        let (_presenter, _window) = the_desk(cx);
        let desk = the_desk_window(cx);

        cx.update(|cx| open_no_desk(cx, "Burrow's service is not running on this computer."));
        cx.run_until_parked();

        let windows = cx.windows();
        assert_eq!(windows.len(), 1);
        assert_ne!(windows[0].window_id(), desk.window_id());
        let mut window = VisualTestContext::from_window(windows[0], cx);
        assert!(
            saseon::test::a11y_tree(&mut window)
                .contains("Burrow's service is not running on this computer.")
        );
    }

    /// The window that says why there is no desk, alone and active.
    fn no_desk(cx: &mut TestAppContext) -> VisualTestContext {
        cx.update(|cx| open_no_desk(cx, "Burrow's service is not running on this computer."));
        cx.run_until_parked();
        let mut window = VisualTestContext::from_window(cx.windows()[0], cx);
        window.update(|window, _| window.activate_window());
        cx.run_until_parked();
        window
    }

    #[saseon::test]
    fn enter_presses_close_in_the_window_that_says_why(cx: &mut TestAppContext) {
        let mut window = no_desk(cx);

        window.simulate_keystrokes("enter");
        release_key(cx, &mut window, "enter");

        assert_eq!(cx.windows(), vec![]);
    }

    #[saseon::test]
    fn escape_closes_the_window_that_says_why(cx: &mut TestAppContext) {
        let mut window = no_desk(cx);

        window.simulate_keystrokes("escape");
        cx.run_until_parked();

        assert_eq!(cx.windows(), vec![]);
    }

    #[saseon::test]
    fn pressing_the_notice_closes_it(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        presenter.present(snapshot_telling(1, "air", "air-13", Vec::new()));
        cx.run_until_parked();

        press_the_notice(&mut window);
        let_it_go(cx);
        assert_eq!(notice_bounds(&mut window), None);

        presenter.present(snapshot_telling(
            1,
            "air",
            "air-13",
            vec![waiting("air", "air-13")],
        ));
        cx.run_until_parked();
        assert_eq!(
            notice_bounds(&mut window),
            None,
            "the same news does not come back"
        );
    }

    fn shelf_is_focused(cx: &mut TestAppContext) -> bool {
        let root = the_root(cx);
        the_desk_window(cx)
            .update(cx, |_, window, cx| {
                root.read(cx).shelf_is_focused(window, cx)
            })
            .expect("the window is open")
    }

    fn window_is_active(cx: &mut TestAppContext) -> bool {
        the_desk_window(cx)
            .update(cx, |_, window, _| window.is_window_active())
            .expect("the window is open")
    }

    fn press_banner_tagged(cx: &mut TestAppContext, tag: &str) {
        cx.simulate_system_notification_response(SystemNotificationResponse {
            tag: tag.to_owned().into(),
            action_id: None,
        });
        cx.run_until_parked();
    }

    #[saseon::test]
    fn pressing_the_notice_puts_the_keyboard_focus_on_the_shelf(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        activate(cx);
        presenter.present(snapshot_telling(
            1,
            "pi",
            "pi-zero",
            vec![waiting("pi", "pi-zero")],
        ));
        cx.run_until_parked();
        assert!(!shelf_is_focused(cx), "nothing has the focus yet");

        press_the_notice(&mut window);

        assert!(shelf_is_focused(cx), "the shelf has the focus");
        let_it_go(cx);
        assert_eq!(notice_bounds(&mut window), None, "the notice is gone");
    }

    #[saseon::test]
    fn a_new_notice_takes_the_place_of_the_one_before(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        presenter.present(snapshot_telling(1, "air", "air-13", Vec::new()));
        cx.run_until_parked();
        let_it_go(cx);

        presenter.present(snapshot_telling(2, "pi", "pi-zero", Vec::new()));
        cx.run_until_parked();
        let_it_go(cx);

        let nodes = accessibility_nodes(&mut window);
        let told: Vec<_> = nodes
            .iter()
            .filter(|node| node["aria"]["role"] == "Alert")
            .map(|node| node["aria"]["label"].clone())
            .collect();
        assert_eq!(
            told,
            ["pi-zero found nearby. It waits on the shelf below the board."]
        );
    }

    #[saseon::test]
    fn burrow_opened_again_brings_the_desk_forward(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        activate(cx);
        window.deactivate_window();
        let desk = the_desk_window(cx);
        let is_active = |cx: &mut TestAppContext| {
            desk.update(cx, |_, window, _| window.is_window_active())
                .expect("the desk window is open")
        };
        assert!(!is_active(cx));

        presenter.bring_forward();
        cx.run_until_parked();

        assert!(is_active(cx));
    }

    #[saseon::test]
    fn pressing_a_banner_brings_the_window_forward_with_the_shelf_focused(cx: &mut TestAppContext) {
        let mut ui = the_desk_with_an_app_identity(cx);
        assert!(!window_is_active(cx), "the window starts behind");
        ui.notifier.notify(&found("pi", "pi-zero"));
        cx.run_until_parked();
        let tag = cx.shown_system_notifications()[0].tag.to_string();

        press_banner_tagged(cx, &tag);

        assert!(window_is_active(cx), "the window came forward");
        assert!(shelf_is_focused(cx), "the shelf has the focus");
    }

    #[saseon::test]
    fn a_press_on_a_banner_from_elsewhere_changes_nothing(cx: &mut TestAppContext) {
        let _ui = the_desk_with_an_app_identity(cx);

        press_banner_tagged(cx, "other:1");

        assert!(!window_is_active(cx), "the window stays behind");
        assert!(!shelf_is_focused(cx), "the shelf has no focus");
    }

    #[saseon::test]
    fn a_press_on_a_banner_after_the_window_closed_does_nothing(cx: &mut TestAppContext) {
        let mut ui = the_desk_with_an_app_identity(cx);
        ui.notifier.notify(&found("pi", "pi-zero"));
        cx.run_until_parked();
        let tag = cx.shown_system_notifications()[0].tag.to_string();
        the_desk_window(cx)
            .update(cx, |_, window, _| window.remove_window())
            .expect("the window is open");
        cx.run_until_parked();

        press_banner_tagged(cx, &tag);

        assert_eq!(cx.windows(), vec![]);
    }

    #[saseon::test]
    fn a_notice_moves_nothing(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        presenter.present(snapshot_with(vec![waiting("air", "air-13")]));
        cx.run_until_parked();
        let before = window.debug_bounds("shelf-card-air");
        assert!(before.is_some(), "the card is drawn");

        presenter.present(snapshot_telling(
            1,
            "air",
            "air-13",
            vec![waiting("air", "air-13")],
        ));
        cx.run_until_parked();

        assert!(notice_bounds(&mut window).is_some(), "the notice is drawn");
        assert_eq!(window.debug_bounds("shelf-card-air"), before);
    }

    fn a_desk_telling_pi_zero(cx: &mut TestAppContext) -> (UiPresenter, VisualTestContext) {
        let (mut presenter, window) = the_desk(cx);
        activate(cx);
        presenter.present(snapshot_telling(
            1,
            "pi",
            "pi-zero",
            vec![waiting("pi", "pi-zero")],
        ));
        cx.run_until_parked();
        (presenter, window)
    }

    fn press_keys(cx: &mut TestAppContext, window: &mut VisualTestContext, keys: &str) {
        window.simulate_keystrokes(keys);
        cx.run_until_parked();
    }

    /// What has the keyboard focus, as a screen reader names it.
    fn focused(window: &mut VisualTestContext) -> Option<String> {
        saseon::test::a11y_tree(window)
            .lines()
            .find(|line| line.ends_with("focused"))
            .and_then(|line| line.split('"').nth(1))
            .map(str::to_owned)
    }

    /// Presses Tab until `name` has the focus.
    fn tab_to(cx: &mut TestAppContext, window: &mut VisualTestContext, name: &str) {
        let mut passed = Vec::new();
        while passed.len() < 40 {
            press_keys(cx, window, "tab");
            let stop = focused(window);
            if stop.as_deref() == Some(name) {
                return;
            }
            passed.push(stop);
        }
        panic!("Tab does not reach {name}: {passed:?}");
    }

    /// The panes of System Settings a Mac's desk opens, which the other systems have no buttons for.
    const PERMISSION_BUTTONS: [&str; 2] = ["Open Accessibility", "Open Input Monitoring"];

    /// Lets go of a key that `press_keys` pressed, which is what a press on a focused control waits for.
    fn release_key(cx: &mut TestAppContext, window: &mut VisualTestContext, key: &'static str) {
        let keystroke = Keystroke::parse(key).expect("a key GPUI knows");
        window.update(|window, cx| {
            window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
        });
        cx.run_until_parked();
    }

    #[saseon::test]
    fn tab_goes_round_the_window_and_then_to_the_notice(cx: &mut TestAppContext) {
        let (_presenter, mut window) = a_desk_telling_pi_zero(cx);
        let_it_go(cx);

        let mut stops: Vec<String> = Vec::new();
        loop {
            press_keys(cx, &mut window, "tab");
            let stop = focused(&mut window).expect("Tab goes somewhere");
            if stops.first() == Some(&stop) {
                break;
            }
            assert!(!shelf_is_focused(cx), "the shelf itself is no stop");
            stops.push(stop);
        }

        stops.retain(|stop| !PERMISSION_BUTTONS.contains(&stop.as_str()));
        assert_eq!(
            stops,
            [
                "Place: Home",
                "Stop",
                "Desk",
                "this-mac, column C, row 2, this computer",
                "Ignore pi-zero",
                "Place pi-zero",
                "Copy this computer's key",
                "Paste a key\u{2026}",
                "Debug window",
                "pi-zero found nearby. It waits on the shelf below the board.",
                "Close",
            ]
        );
    }

    #[saseon::test]
    fn enter_on_the_notice_presses_it(cx: &mut TestAppContext) {
        let (_presenter, mut window) = a_desk_telling_pi_zero(cx);
        let_it_go(cx);
        tab_to(
            cx,
            &mut window,
            "pi-zero found nearby. It waits on the shelf below the board.",
        );

        press_keys(cx, &mut window, "enter");
        release_key(cx, &mut window, "enter");

        assert!(shelf_is_focused(cx), "the shelf has the focus");
        let_it_go(cx);
        assert_eq!(notice_bounds(&mut window), None, "the notice is gone");
    }

    #[saseon::test]
    fn the_focus_ring_shows_after_the_keyboard_and_not_after_the_pointer(cx: &mut TestAppContext) {
        let (_presenter, mut window) = a_desk_telling_pi_zero(cx);
        let_it_go(cx);
        assert!(
            window.debug_bounds("focus-ring").is_none(),
            "nothing is focused"
        );

        tab_to(cx, &mut window, "Ignore pi-zero");
        assert!(ring_is_round(&mut window, "shelf-ignore-pi"));

        press_the_notice(&mut window);
        cx.run_until_parked();
        assert!(
            shelf_is_focused(cx),
            "the press sent the focus to the shelf"
        );
        assert!(
            window.debug_bounds("focus-ring").is_none(),
            "a pointer does not draw a ring"
        );
    }

    /// Whether the keyboard's ring stands round the box with this key.
    fn ring_is_round(window: &mut VisualTestContext, key: &'static str) -> bool {
        let element = row_bounds(window, key);
        window.debug_bounds("focus-ring").is_some_and(|ring| {
            ring.center() == element.center()
                && ring.size.width > element.size.width
                && ring.size.width < element.size.width + px(12.)
        })
    }

    fn open_page_is(window: &mut VisualTestContext, name: &str) -> bool {
        let nodes = accessibility_nodes(window);
        node_named(&nodes, "Heading", name).is_some() && tab_is_selected(&nodes, name)
    }

    #[saseon::test]
    fn the_open_tab_is_the_stop_whichever_page_is_open(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);
        activate(cx);
        for (keys, page) in [("cmd-1", "Desk"), ("cmd-2", "Settings"), ("cmd-3", "Log")] {
            press_keys(cx, &mut window, keys);

            tab_to(cx, &mut window, "Start");
            press_keys(cx, &mut window, "tab");

            assert_eq!(focused(&mut window).as_deref(), Some(page));
        }
    }

    #[saseon::test]
    fn arrow_keys_go_along_the_tabs_and_space_opens_the_page(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);
        activate(cx);
        tab_to(cx, &mut window, "Desk");

        for (key, name) in [
            ("down", "Settings"),
            ("down", "Log"),
            ("down", "Desk"),
            ("up", "Log"),
            ("home", "Desk"),
            ("end", "Log"),
        ] {
            press_keys(cx, &mut window, key);
            assert_eq!(focused(&mut window).as_deref(), Some(name), "{key}");
            assert!(open_page_is(&mut window, "Desk"), "{key} opens nothing");
        }

        press_keys(cx, &mut window, "space");
        release_key(cx, &mut window, "space");

        assert!(open_page_is(&mut window, "Log"));
        assert_eq!(focused(&mut window).as_deref(), Some("Log"));
    }

    #[saseon::test]
    fn cmd_or_ctrl_and_a_number_opens_its_page_from_anywhere(cx: &mut TestAppContext) {
        let mut window = the_desk_with_pi_on_the_shelf(cx);
        activate(cx);

        for (keys, page) in [("cmd-2", "Settings"), ("ctrl-3", "Log"), ("cmd-1", "Desk")] {
            press_keys(cx, &mut window, keys);
            assert!(open_page_is(&mut window, page), "{keys} opens {page}");
        }

        tab_to(cx, &mut window, "Ignore pi-zero");
        press_keys(cx, &mut window, "ctrl-2");
        assert!(
            open_page_is(&mut window, "Settings"),
            "ctrl-2 from the shelf"
        );
    }

    #[saseon::test]
    fn pressing_a_tab_focuses_it_without_a_ring(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);
        activate(cx);

        press_tab(&mut window, Page::Log);

        assert!(open_page_is(&mut window, "Log"));
        assert!(
            window.debug_bounds("focus-ring").is_none(),
            "a pointer does not draw a ring"
        );
        assert_eq!(focused(&mut window).as_deref(), Some("Log"));
    }

    /// Whether the notice stands over the panel's top right: 16px under its top and 24px in from its right, the
    /// draft's `top-4 right-6`, to the window's own line.
    fn notice_at_the_panels_top_right(window: &mut VisualTestContext) -> bool {
        let panel = row_bounds(window, "window-panel");
        notice_bounds(window).is_some_and(|notice| {
            let inside = [notice.top() - panel.top(), panel.right() - notice.right()];
            inside
                .into_iter()
                .zip([16., 24.])
                .all(|(actual, wanted)| (f32::from(actual) - wanted).abs() <= 1.)
        })
    }

    #[saseon::test]
    fn a_notice_shows_on_every_page(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        activate(cx);
        presenter.present(snapshot_telling(
            1,
            "pi",
            "pi-zero",
            vec![waiting("pi", "pi-zero")],
        ));
        cx.run_until_parked();
        let_it_go(cx);
        assert!(notice_at_the_panels_top_right(&mut window), "on the Desk");

        for page in [Page::Settings, Page::Log, Page::Desk] {
            press_tab(&mut window, page);

            assert!(
                notice_at_the_panels_top_right(&mut window),
                "the notice is still there with {page:?} open"
            );
        }
    }

    #[saseon::test]
    fn pressing_the_notice_opens_the_desk_with_the_shelf_focused(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        activate(cx);
        press_tab(&mut window, Page::Settings);
        presenter.present(snapshot_telling(
            1,
            "pi",
            "pi-zero",
            vec![waiting("pi", "pi-zero")],
        ));
        cx.run_until_parked();
        assert!(open_page_is(&mut window, "Settings"), "Settings is open");
        assert!(!shelf_is_focused(cx), "the shelf has no focus yet");

        press_the_notice(&mut window);

        assert!(open_page_is(&mut window, "Desk"), "the Desk is open");
        assert_eq!(card_names(cx), ["pi-zero"]);
        assert!(
            window.debug_bounds("shelf-card-pi").is_some(),
            "pi-zero waits on the shelf"
        );
        assert!(shelf_is_focused(cx), "the shelf has the focus");
        let_it_go(cx);
        assert_eq!(notice_bounds(&mut window), None, "the notice is gone");
    }

    #[saseon::test]
    fn pressing_a_banner_on_another_page_opens_the_desk(cx: &mut TestAppContext) {
        let mut ui = the_desk_with_an_app_identity(cx);
        let mut window = VisualTestContext::from_window(the_desk_window(cx), cx);
        press_tab(&mut window, Page::Log);
        assert!(open_page_is(&mut window, "Log"), "the Log is open");
        assert!(!window_is_active(cx), "the window starts behind");
        ui.notifier.notify(&found("pi", "pi-zero"));
        cx.run_until_parked();
        let tag = cx.shown_system_notifications()[0].tag.to_string();

        press_banner_tagged(cx, &tag);

        assert!(window_is_active(cx), "the window came forward");
        assert!(open_page_is(&mut window, "Desk"), "the Desk is open");
        assert!(shelf_is_focused(cx), "the shelf has the focus");
    }

    #[saseon::test]
    fn pressing_a_connected_notice_opens_the_desk_page(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        activate(cx);
        press_tab(&mut window, Page::Settings);
        presenter.present(snapshot_telling_news(
            1,
            news_of(NoticeKind::Connected, "thinkpad", "thinkpad"),
            vec![],
        ));
        cx.run_until_parked();
        assert!(open_page_is(&mut window, "Settings"), "Settings is open");

        press_the_notice(&mut window);

        assert!(open_page_is(&mut window, "Desk"), "the Desk is open");
        assert!(!shelf_is_focused(cx), "the shelf has no focus");
        let_it_go(cx);
        assert_eq!(notice_bounds(&mut window), None, "the notice is gone");
    }

    #[saseon::test]
    fn pressing_a_clipboard_too_big_notice_opens_the_desk(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        activate(cx);
        press_tab(&mut window, Page::Log);
        presenter.present(snapshot_telling_news(
            1,
            news_of(NoticeKind::ClipboardTooBig, "desk", "desk-pc"),
            vec![],
        ));
        cx.run_until_parked();
        assert!(open_page_is(&mut window, "Log"));
        let nodes = accessibility_nodes(&mut window);
        assert!(node_named(&nodes, "Alert", "desk-pc copied something too big to share. Pasting here gives the last thing that came over.").is_some());
        press_the_notice(&mut window);
        assert!(open_page_is(&mut window, "Desk"));
        // Selecting and focusing the computer on the board comes with U5b.
    }

    #[saseon::test]
    fn a_connected_notice_is_read_as_a_sentence_and_can_be_pressed(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        presenter.present(snapshot_telling_news(
            1,
            news_of(NoticeKind::Connected, "thinkpad", "thinkpad"),
            vec![],
        ));
        cx.run_until_parked();

        let tree = saseon::test::a11y_tree(&mut window);

        assert!(
            tree.contains(r#"Alert "thinkpad connected."  on_action=Click,Focus"#),
            "{tree}"
        );
    }

    #[saseon::test]
    fn a_banner_for_a_computer_that_connected_says_connected(cx: &mut TestAppContext) {
        let mut ui = the_desk_with_an_app_identity(cx);

        ui.notifier
            .notify(&news_of(NoticeKind::Connected, "desk", "desk-pc"));
        cx.run_until_parked();

        assert_eq!(
            cx.shown_system_notifications(),
            [SystemNotification {
                tag: "connected:desk".into(),
                title: "desk-pc".into(),
                body: "Connected.".into(),
                actions: Vec::new(),
            }]
        );
    }

    #[saseon::test]
    fn the_clipboard_too_big_banner_opens_the_desk(cx: &mut TestAppContext) {
        let mut ui = the_desk_with_an_app_identity(cx);
        let mut window = VisualTestContext::from_window(the_desk_window(cx), cx);
        press_tab(&mut window, Page::Log);
        ui.notifier
            .notify(&news_of(NoticeKind::ClipboardTooBig, "desk", "desk-pc"));
        cx.run_until_parked();
        assert_eq!(
            cx.shown_system_notifications(),
            [SystemNotification {
                tag: "clipboard-too-big:desk".into(),
                title: "desk-pc".into(),
                body: "Clipboard too big to share.".into(),
                actions: Vec::new(),
            }]
        );
        press_banner_tagged(cx, "clipboard-too-big:desk");
        assert!(open_page_is(&mut window, "Desk"));
    }

    #[saseon::test]
    fn pressing_a_disconnected_banner_on_another_page_opens_the_desk(cx: &mut TestAppContext) {
        let mut ui = the_desk_with_an_app_identity(cx);
        let mut window = VisualTestContext::from_window(the_desk_window(cx), cx);
        press_tab(&mut window, Page::Log);
        assert!(open_page_is(&mut window, "Log"), "the Log is open");
        assert!(!window_is_active(cx), "the window starts behind");
        ui.notifier
            .notify(&news_of(NoticeKind::Disconnected, "desk", "desk-pc"));
        cx.run_until_parked();
        let tag = cx.shown_system_notifications()[0].tag.to_string();

        press_banner_tagged(cx, &tag);

        assert!(window_is_active(cx), "the window came forward");
        assert!(open_page_is(&mut window, "Desk"), "the Desk is open");
        assert!(!shelf_is_focused(cx), "the shelf has no focus");
    }

    fn dot_is_on_the_desk_tab(window: &mut VisualTestContext) -> bool {
        window.debug_bounds(DESK_DOT).is_some()
    }

    /// The mark on the Desk tab while a computer waits on its shelf.
    const DESK_DOT: &str = "window-tabs-tab-0-dot";

    #[saseon::test]
    fn the_desk_tab_has_a_dot_while_a_computer_waits_on_another_page(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        presenter.present(snapshot_with(vec![waiting("pi", "pi-zero")]));
        cx.run_until_parked();
        assert_eq!(
            window.debug_bounds(DESK_DOT),
            None,
            "no dot while the Desk is open"
        );

        press_tab(&mut window, Page::Settings);
        assert!(dot_is_on_the_desk_tab(&mut window), "Settings is open");

        presenter.present(snapshot_with(vec![]));
        cx.run_until_parked();
        assert_eq!(
            window.debug_bounds(DESK_DOT),
            None,
            "no dot with nobody on the shelf"
        );

        presenter.present(snapshot_with(vec![waiting("pi", "pi-zero")]));
        cx.run_until_parked();
        assert!(dot_is_on_the_desk_tab(&mut window), "a computer came again");
        press_tab(&mut window, Page::Log);
        assert!(dot_is_on_the_desk_tab(&mut window), "the Log is open");

        press_tab(&mut window, Page::Desk);
        assert_eq!(
            window.debug_bounds(DESK_DOT),
            None,
            "the Desk is open again"
        );
    }

    /// The desk over a core that has heard pi-zero on its network, with the screen shown pi-zero waiting.
    fn the_desk_over_a_core_that_heard_pi(
        cx: &mut TestAppContext,
    ) -> (Outbox, RunningCore, UiPresenter, VisualTestContext) {
        let (to_core, inbox) = mailbox();
        let core = start_core(inbox);
        let mut ui = cx.update(|cx| open_desk(cx, to_core.clone(), no_remote_screens()));
        cx.run_until_parked();
        let window = VisualTestContext::from_window(the_desk_window(cx), cx);
        core.network.hear(&nearby("pi", "pi-zero"));
        ui.presenter
            .present(snapshot_with(vec![waiting("pi", "pi-zero")]));
        cx.run_until_parked();
        (to_core, core, ui.presenter, window)
    }

    fn press_button(window: &mut VisualTestContext, key: &'static str) {
        let button = row_bounds(window, key);
        window.simulate_click(button.center(), Modifiers::none());
        window.run_until_parked();
    }

    #[saseon::test]
    fn pressing_ignore_tells_the_core_and_the_card_greys_out_in_place(cx: &mut TestAppContext) {
        let (to_core, core, mut presenter, mut window) = the_desk_over_a_core_that_heard_pi(cx);
        let before = window.debug_bounds("shelf-card-pi");

        press_button(&mut window, "shelf-ignore-pi");

        let (snapshot, _) = core.quit(&to_core);
        assert_eq!(snapshot.shelf, [ignored("pi", "pi-zero")]);
        // The test shows the screen what the core decided, as the presenter would.
        presenter.present(snapshot);
        cx.run_until_parked();
        let nodes = accessibility_nodes(&mut window);
        assert!(
            node_named(&nodes, "Button", "Restore pi-zero").is_some(),
            "the card offers to take it back"
        );
        assert!(node_named(&nodes, "Button", "Ignore pi-zero").is_none());
        assert!(
            node_named(&nodes, "Group", "pi-zero, macOS, ignored").is_some(),
            "the card says it is ignored"
        );
        assert_eq!(
            window.debug_bounds("shelf-card-pi"),
            before,
            "the card keeps its place"
        );
    }

    #[saseon::test]
    fn the_shelf_card_says_its_name_system_and_standing(cx: &mut TestAppContext) {
        let mut window = the_desk_with_pi_on_the_shelf(cx);

        let nodes = accessibility_nodes(&mut window);

        assert!(
            node_named(&nodes, "Group", "pi-zero, macOS, waiting").is_some(),
            "the card is a group with its name, system and standing"
        );
    }

    #[saseon::test]
    fn pressing_restore_takes_the_computer_back(cx: &mut TestAppContext) {
        let (to_core, core, mut presenter, mut window) = the_desk_over_a_core_that_heard_pi(cx);
        to_core.send(Msg::Ignore(id("pi")));
        presenter.present(snapshot_with(vec![ignored("pi", "pi-zero")]));
        cx.run_until_parked();

        press_button(&mut window, "shelf-restore-pi");

        let (snapshot, _) = core.quit(&to_core);
        assert_eq!(snapshot.shelf, [waiting("pi", "pi-zero")]);
    }

    #[saseon::test]
    fn pressing_place_and_then_a_free_cell_places_the_computer(cx: &mut TestAppContext) {
        let (to_core, core, _presenter, mut window) = the_desk_over_a_core_that_heard_pi(cx);

        press_button(&mut window, "shelf-place-pi");
        press_button(&mut window, "board-put-D2");

        let (snapshot, _) = core.quit(&to_core);
        let cell_of_pi = snapshot
            .desk
            .iter()
            .find(|on_desk| on_desk.computer.id == id("pi"))
            .map(|on_desk| on_desk.cell);
        assert_eq!(cell_of_pi, Cell::new(3, 1));
        assert_eq!(snapshot.shelf, [placed("pi", "pi-zero")]);
        assert_eq!(
            window.debug_bounds("board-put-D2"),
            None,
            "choosing is over once the cell is pressed"
        );
    }

    #[saseon::test]
    fn pressing_place_again_stops_choosing(cx: &mut TestAppContext) {
        let mut window = the_desk_with_pi_on_the_shelf(cx);

        press_button(&mut window, "shelf-place-pi");
        assert!(
            window.debug_bounds("board-put-D2").is_some(),
            "a free cell takes the computer"
        );
        press_button(&mut window, "shelf-place-pi");

        assert_eq!(window.debug_bounds("board-put-D2"), None);
    }

    #[saseon::test]
    fn escape_stops_choosing(cx: &mut TestAppContext) {
        let mut window = the_desk_with_pi_on_the_shelf(cx);
        activate(cx);
        press_button(&mut window, "shelf-place-pi");
        assert!(window.debug_bounds("board-put-D2").is_some());

        press_keys(cx, &mut window, "escape");

        assert_eq!(window.debug_bounds("board-put-D2"), None);
    }

    #[saseon::test]
    fn ignoring_the_computer_being_placed_stops_choosing(cx: &mut TestAppContext) {
        let mut window = the_desk_with_pi_on_the_shelf(cx);
        press_button(&mut window, "shelf-place-pi");
        assert!(window.debug_bounds("board-put-D2").is_some());

        press_button(&mut window, "shelf-ignore-pi");

        assert_eq!(window.debug_bounds("board-put-D2"), None);
    }

    #[saseon::test]
    fn a_computer_that_is_no_longer_new_is_not_being_placed(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        presenter.present(snapshot_with(vec![waiting("pi", "pi-zero")]));
        cx.run_until_parked();
        press_button(&mut window, "shelf-place-pi");
        assert!(window.debug_bounds("board-put-D2").is_some());

        presenter.present(snapshot_with(vec![placed("pi", "pi-zero")]));
        cx.run_until_parked();

        assert_eq!(window.debug_bounds("board-put-D2"), None);
    }

    #[saseon::test]
    fn pressing_undo_takes_a_placed_computer_off_the_desk(cx: &mut TestAppContext) {
        let (to_core, core, mut presenter, mut window) = the_desk_over_a_core_that_heard_pi(cx);
        to_core.send(Msg::Place {
            computer: id("pi"),
            cell: Cell::new(3, 1).expect("on the desk"),
        });
        // The test shows the screen what the core decided, as the presenter would.
        presenter.present(snapshot_with(vec![placed("pi", "pi-zero")]));
        cx.run_until_parked();

        press_button(&mut window, "shelf-undo-pi");

        let (snapshot, _) = core.quit(&to_core);
        let on_desk: Vec<_> = snapshot
            .desk
            .iter()
            .map(|on_desk| on_desk.computer.id.clone())
            .collect();
        assert_eq!(on_desk, [id("studio")], "this computer stays alone");
        assert_eq!(snapshot.shelf, [waiting("pi", "pi-zero")]);
    }

    /// pi placed on the desk of a core that hears it, with the core's own snapshot shown.
    fn the_desk_with_pi_placed(
        cx: &mut TestAppContext,
    ) -> (Outbox, RunningCore, UiPresenter, VisualTestContext) {
        let (to_core, core, mut presenter, window) = the_desk_over_a_core_that_heard_pi(cx);
        to_core.send(Msg::Place {
            computer: id("pi"),
            cell: Cell::new(3, 1).expect("on the desk"),
        });
        let placed = core.presenter.wait_for("pi on the desk", |snapshot| {
            snapshot
                .desk
                .iter()
                .any(|on_desk| on_desk.computer.id == id("pi"))
        });
        presenter.present(placed);
        cx.run_until_parked();
        (to_core, core, presenter, window)
    }

    #[saseon::test]
    fn remove_in_the_inspector_asks_over_the_window_and_escape_keeps_the_computer(
        cx: &mut TestAppContext,
    ) {
        let (to_core, core, _presenter, mut window) = the_desk_with_pi_placed(cx);
        activate(cx);
        press_button(&mut window, "board-card-pi");

        press_button(&mut window, "inspector-remove");
        let nodes = accessibility_nodes(&mut window);
        assert!(node_named(&nodes, "AlertDialog", "Remove pi-zero?").is_some());
        assert!(
            window.debug_bounds("ask").is_some(),
            "the question stands over the window, in saseon's dialog layer"
        );
        press_keys(cx, &mut window, "escape");

        assert_eq!(window.debug_bounds("ask"), None);
        let (snapshot, _) = core.quit(&to_core);
        assert!(
            snapshot
                .desk
                .iter()
                .any(|on_desk| on_desk.computer.id == id("pi")),
            "pi stays on the desk"
        );
    }

    #[saseon::test]
    fn yes_to_remove_takes_the_computer_off_the_desk(cx: &mut TestAppContext) {
        let (to_core, core, _presenter, mut window) = the_desk_with_pi_placed(cx);
        press_button(&mut window, "board-card-pi");
        press_button(&mut window, "inspector-remove");

        press_button(&mut window, "ask-yes");

        assert_eq!(window.debug_bounds("ask"), None);
        let (snapshot, _) = core.quit(&to_core);
        let on_desk: Vec<_> = snapshot
            .desk
            .iter()
            .map(|on_desk| on_desk.computer.id.clone())
            .collect();
        assert_eq!(on_desk, [id("studio")], "this computer stays alone");
        assert_eq!(snapshot.shelf, [waiting("pi", "pi-zero")]);
    }

    #[saseon::test]
    fn the_key_buttons_tell_the_core_and_only_a_key_leaves_the_clipboard(cx: &mut TestAppContext) {
        let (to_core, inbox) = mailbox();
        let mut presenter = cx
            .update(|cx| open_desk(cx, to_core.clone(), no_remote_screens()))
            .presenter;
        presenter.present(snapshot_with(Vec::new()));
        cx.run_until_parked();
        let mut window = VisualTestContext::from_window(the_desk_window(cx), cx);
        let key = ComputerKey::of(&computer_with_fingerprint(8, "air"), fingerprint(8));

        press_button(&mut window, "inspector-copy-key");
        for copied in [key.to_string(), "a password".to_owned()] {
            cx.write_to_clipboard(ClipboardItem::new_string(copied));
            press_button(&mut window, "inspector-paste-key");
        }

        to_core.send(Msg::Quit);
        let said: Vec<Msg> = std::iter::from_fn(|| Some(inbox.receive()))
            .take_while(|msg| *msg != Msg::Quit)
            .filter(|msg| !matches!(msg, Msg::WindowFocus(_)))
            .collect();
        assert_eq!(
            said,
            [
                Msg::CopyKey,
                Msg::KeyPasted(Some(key)),
                Msg::KeyPasted(None)
            ]
        );
    }

    #[saseon::test]
    fn a_filled_cell_says_who_stands_there_and_takes_nothing(cx: &mut TestAppContext) {
        let mut window = the_desk_with_pi_on_the_shelf(cx);
        press_button(&mut window, "shelf-place-pi");

        let nodes = accessibility_nodes(&mut window);
        assert!(
            node_named(&nodes, "Button", "C2 is taken by this-mac").is_some(),
            "the filled cell names the computer in it"
        );
        press_button(&mut window, "board-taken-C2");

        assert!(
            window.debug_bounds("board-put-D2").is_some(),
            "pressing a filled cell leaves the choosing as it was"
        );
    }

    #[saseon::test]
    fn the_place_button_says_cancel_while_choosing(cx: &mut TestAppContext) {
        let mut window = the_desk_with_pi_on_the_shelf(cx);
        let nodes = accessibility_nodes(&mut window);
        let place =
            node_named(&nodes, "Button", "Place pi-zero").expect("the button offers to place");
        assert_eq!(place["aria"]["toggled"], "False");

        press_button(&mut window, "shelf-place-pi");

        let nodes = accessibility_nodes(&mut window);
        assert!(node_named(&nodes, "Button", "Place pi-zero").is_none());
        let cancel = node_named(&nodes, "Button", "Cancel").expect("the button offers to cancel");
        assert_eq!(cancel["aria"]["toggled"], "True");
        assert!(node_named(&nodes, "Button", "Put pi-zero here").is_some());
    }

    #[saseon::test]
    fn enter_on_a_focused_ignore_button_ignores_the_computer(cx: &mut TestAppContext) {
        let (to_core, core, _presenter, mut window) = the_desk_over_a_core_that_heard_pi(cx);
        activate(cx);

        tab_to(cx, &mut window, "Ignore pi-zero");
        press_keys(cx, &mut window, "enter");
        release_key(cx, &mut window, "enter");

        let (snapshot, _) = core.quit(&to_core);
        assert_eq!(snapshot.shelf, [ignored("pi", "pi-zero")]);
    }

    #[saseon::test]
    fn the_desk_tab_dot_leaves_out_ignored_computers(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        presenter.present(snapshot_with(vec![ignored("pi", "pi-zero")]));
        cx.run_until_parked();

        press_tab(&mut window, Page::Settings);
        assert_eq!(
            window.debug_bounds(DESK_DOT),
            None,
            "an ignored computer is no news"
        );

        presenter.present(snapshot_with(vec![
            ignored("pi", "pi-zero"),
            waiting("air", "air-13"),
        ]));
        cx.run_until_parked();
        assert!(dot_is_on_the_desk_tab(&mut window), "a new one is");
    }

    #[saseon::test]
    fn quit_ends_the_core(cx: &mut TestAppContext) {
        let (to_core, inbox) = mailbox();
        let core = start_core(inbox);
        let _ui = cx.update(|cx| open_desk(cx, to_core, no_remote_screens()));
        cx.run_until_parked();

        cx.dispatch_action(the_desk_window(cx), saseon::app::Quit);

        // Nothing else sends Quit, so the join returns only if the action did.
        core.thread
            .join()
            .expect("the core loop ends when Quit is run");
    }

    #[cfg(target_os = "macos")]
    #[saseon::test]
    fn cmd_q_ends_the_core(cx: &mut TestAppContext) {
        let (to_core, inbox) = mailbox();
        let core = start_core(inbox);
        let _ui = cx.update(|cx| open_desk(cx, to_core, no_remote_screens()));
        cx.run_until_parked();
        let mut window = VisualTestContext::from_window(the_desk_window(cx), cx);

        window.simulate_keystrokes("cmd-q");

        core.thread
            .join()
            .expect("the core loop ends when Cmd-Q is pressed");
    }

    /// Close as the user presses it on this system.
    const CLOSE: &str = if cfg!(target_os = "macos") {
        "cmd-w"
    } else {
        "alt-f4"
    };

    /// Set by the desk's Close, where something brings the desk back.
    struct ClosedDesk;
    impl saseon::Global for ClosedDesk {}

    /// The desk window in front, whose Close only says that it ran.
    fn the_desk_that_says_it_closed(cx: &mut TestAppContext) -> (UiPresenter, VisualTestContext) {
        let (presenter, window) = the_desk(cx);
        cx.update(|cx| close_puts_away(cx, |cx| cx.set_global(ClosedDesk)));
        activate(cx);
        cx.run_until_parked();
        (presenter, window)
    }

    fn desk_closed(cx: &mut TestAppContext) -> bool {
        cx.run_until_parked();
        cx.update(|cx| cx.has_global::<ClosedDesk>())
    }

    #[saseon::test]
    fn the_close_key_on_the_desk_does_what_its_close_does(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk_that_says_it_closed(cx);
        assert!(!desk_closed(cx));

        window.simulate_keystrokes(CLOSE);

        assert!(desk_closed(cx));
        assert_eq!(cx.windows().len(), 1, "it is kept to come back");
    }

    #[saseon::test]
    fn the_system_closing_the_desk_is_its_close_too(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk_that_says_it_closed(cx);

        assert!(!window.simulate_close(), "the system is told to leave it");

        assert!(desk_closed(cx));
    }

    #[saseon::test]
    fn the_close_key_on_the_debug_window_leaves_the_desk(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk_that_says_it_closed(cx);
        press_button(&mut window, "debug-window");
        let mut debug = VisualTestContext::from_window(the_debug_window(cx), cx);
        debug.update(|window, _| window.activate_window());
        debug.run_until_parked();

        debug.simulate_keystrokes(CLOSE);
        cx.run_until_parked();

        assert!(!desk_closed(cx));
        assert_eq!(cx.windows(), [the_desk_window(cx)]);
    }

    fn the_debug_window(cx: &TestAppContext) -> AnyWindowHandle {
        cx.read(|cx| {
            cx.windows()
                .into_iter()
                .find(|&window| saseon::window::view::<DebugWindow>(window, cx).is_some())
        })
        .expect("the debug window is open")
    }

    /// Whether the footer's button shows the debug window open.
    fn debug_button_is_pressed(window: &mut VisualTestContext) -> bool {
        let nodes = accessibility_nodes(window);
        let button =
            node_named(&nodes, "Button", "Debug window").expect("the footer has the button");
        button["aria"]["toggled"] == "True"
    }

    #[saseon::test]
    fn pressing_the_debug_button_opens_the_debug_window(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);
        assert!(!debug_button_is_pressed(&mut window));

        press_button(&mut window, "debug-window");

        assert_eq!(cx.windows().len(), 2, "the debug window is a second window");
        let mut debug = VisualTestContext::from_window(the_debug_window(cx), cx);
        let nodes = accessibility_nodes(&mut debug);
        assert!(
            node_named(&nodes, "List", "Computers").is_some(),
            "the new window lists the computers"
        );
        assert!(
            debug_button_is_pressed(&mut window),
            "the button is pressed in"
        );
    }

    #[saseon::test]
    fn pressing_the_debug_button_again_closes_it(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);
        press_button(&mut window, "debug-window");

        press_button(&mut window, "debug-window");

        assert_eq!(cx.windows().len(), 1, "only the desk window is left");
        assert!(
            !debug_button_is_pressed(&mut window),
            "the button is out again"
        );
    }

    #[saseon::test]
    fn the_close_button_closes_the_debug_window_and_unpresses_the_footer_button(
        cx: &mut TestAppContext,
    ) {
        let (_presenter, mut window) = the_desk(cx);
        press_button(&mut window, "debug-window");
        let mut debug = VisualTestContext::from_window(the_debug_window(cx), cx);

        press_button(&mut debug, "window-bar-close");

        assert_eq!(cx.windows().len(), 1, "only the desk window is left");
        assert!(
            !debug_button_is_pressed(&mut window),
            "the button is out again"
        );
        press_button(&mut window, "debug-window");
        assert_eq!(cx.windows().len(), 2, "it opens again");
    }

    #[saseon::test]
    fn the_debug_window_opens_at_the_bottom_right_of_the_screen(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);
        let screen = window
            .update(|window, cx| window.display(cx))
            .expect("the desk window is on a screen")
            .visible_bounds();

        press_button(&mut window, "debug-window");

        let bounds = the_debug_window(cx)
            .update(cx, |_, window, _| window.bounds())
            .expect("the debug window is open");
        assert_eq!(
            bounds.bottom_right(),
            screen.bottom_right() - point(px(24.), px(24.))
        );
    }

    #[saseon::test]
    fn the_keyboard_reaches_the_debug_button_and_enter_opens_the_window(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);
        activate(cx);
        tab_to(cx, &mut window, "Debug window");

        press_keys(cx, &mut window, "enter");
        release_key(cx, &mut window, "enter");

        assert_eq!(cx.windows().len(), 2, "Enter opened the debug window");
        assert!(debug_button_is_pressed(&mut window));
    }

    #[saseon::test]
    fn closing_the_desk_window_closes_the_debug_window(cx: &mut TestAppContext) {
        let (_presenter, mut window) = the_desk(cx);
        let desk = the_desk_window(cx);
        press_button(&mut window, "debug-window");
        assert_eq!(cx.windows().len(), 2);

        desk.update(cx, |_, window, _| window.remove_window())
            .expect("the desk window is open");
        cx.run_until_parked();

        assert_eq!(cx.windows(), vec![]);
    }

    /// Whether the debug window has a fact with this value.
    fn debug_window_tells(window: &mut VisualTestContext, value: &str) -> bool {
        accessibility_nodes(window)
            .iter()
            .any(|node| node["aria"]["value"] == value)
    }

    #[saseon::test]
    fn the_debug_window_shows_what_the_core_presented_before_it_opened(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        presenter.present(one_of_two_connected());
        cx.run_until_parked();

        press_button(&mut window, "debug-window");

        let mut debug = VisualTestContext::from_window(the_debug_window(cx), cx);
        assert!(debug_window_tells(&mut debug, "24801 auto"));
    }

    #[saseon::test]
    fn a_snapshot_while_the_debug_window_is_open_shows_in_it(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        press_button(&mut window, "debug-window");
        let mut debug = VisualTestContext::from_window(the_debug_window(cx), cx);
        assert!(!debug_window_tells(&mut debug, "24801 auto"));

        presenter.present(one_of_two_connected());
        cx.run_until_parked();

        assert!(debug_window_tells(&mut debug, "24801 auto"));
    }

    fn debug_window_size_now(cx: &mut TestAppContext) -> Size<Pixels> {
        the_debug_window(cx)
            .update(cx, |_, window, _| window.bounds().size)
            .expect("the debug window is open")
    }

    #[saseon::test]
    fn the_debug_window_grows_with_the_computers_on_the_desk(cx: &mut TestAppContext) {
        let (mut presenter, mut window) = the_desk(cx);
        press_button(&mut window, "debug-window");
        let alone = debug_window_size_now(cx);

        presenter.present(one_of_two_connected());
        cx.run_until_parked();
        let with_two = debug_window_size_now(cx);
        presenter.present(listening_snapshot(&[(
            "desk-pc",
            ComputerStatus::Connected,
        )]));
        cx.run_until_parked();
        let with_one = debug_window_size_now(cx);

        assert!(alone.height < with_one.height && with_one.height < with_two.height);
        assert_eq!([alone.width, with_one.width], [with_two.width; 2]);
    }

    /// air-13, which placed this computer on its own desk and asks to be placed too.
    fn air() -> burrow_domain::Computer {
        computer_with_fingerprint(8, "air-13")
    }

    /// The desk over a core that air asks to pair with: a connection from air stands and air said where it put this
    /// computer. The test shows the screen the core's ask, as the presenter would.
    fn the_desk_asked_by_air(
        cx: &mut TestAppContext,
    ) -> (Outbox, RunningCore, UiPresenter, VisualTestContext) {
        let (to_core, inbox) = mailbox();
        let core = start_core(inbox);
        let mut ui = cx.update(|cx| open_desk(cx, to_core.clone(), no_remote_screens()));
        cx.run_until_parked();
        let window = VisualTestContext::from_window(the_desk_window(cx), cx);
        // The keys go to the window the user is in.
        activate(cx);
        let connection = ConnectionId::new(1);
        to_core.send(Msg::Connected {
            connection,
            peer: Peer {
                fingerprint: fingerprint(8),
                key_exchange: KeyExchange::PostQuantum,
                code: pairing_code(482_913),
            },
            direction: Direction::Accepted,
            address: "192.168.0.41:24800"
                .parse()
                .expect("a test address is an IP and a port"),
        });
        to_core.send(Msg::Received {
            connection,
            message: Message::Pair {
                name: air().name,
                os: air().os,
                cell: Cell::new(3, 1).expect("a test cell is on the desk"),
                trust: Trust::WaitsForCode,
            },
        });
        let asked = core
            .presenter
            .wait_for("air asking to pair", |snapshot| snapshot.pairing.is_some());
        ui.presenter.present(asked);
        cx.run_until_parked();
        (to_core, core, ui.presenter, window)
    }

    fn code_typed(window: &mut VisualTestContext) -> Option<String> {
        let nodes = accessibility_nodes(window);
        let code = node_named(&nodes, "TextInput", "Pairing code")?;
        Some(
            code["aria"]["value"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
        )
    }

    #[saseon::test]
    fn a_computer_that_asks_to_pair_brings_the_dialog_over_the_window(cx: &mut TestAppContext) {
        let (to_core, core, _presenter, mut window) = the_desk_asked_by_air(cx);

        assert!(window.debug_bounds("pairing").is_some());
        let nodes = accessibility_nodes(&mut window);

        assert!(
            node_named(
                &nodes,
                "Dialog",
                "air-13 wants to share this keyboard and mouse"
            )
            .is_some()
        );
        assert!(node_named(&nodes, "Button", "Decline").is_some());
        let _ = core.quit(&to_core);
    }

    #[saseon::test]
    fn typing_the_code_pairs_and_the_dialog_goes(cx: &mut TestAppContext) {
        let (to_core, core, mut presenter, mut window) = the_desk_asked_by_air(cx);
        let seen = core.presenter.count();

        press_keys(cx, &mut window, "4 8 2");
        assert_eq!(code_typed(&mut window).as_deref(), Some("482"));
        press_keys(cx, &mut window, "9 1 3");
        // The transport held it against the code air shows.
        to_core.send(Msg::CodeChecked {
            connection: ConnectionId::new(1),
            typed: Typed::Here,
            verdict: Verdict::Right,
        });

        let paired = core
            .presenter
            .wait_for_after(seen, "air on the desk", |snapshot| {
                snapshot.pairing.is_none()
            });
        assert!(
            paired
                .desk
                .iter()
                .any(|on_desk| on_desk.computer.id == air().id),
            "air stands on this desk"
        );
        presenter.present(paired);
        cx.run_until_parked();
        assert_eq!(window.debug_bounds("pairing"), None);
        let _ = core.quit(&to_core);
    }

    #[saseon::test]
    fn escape_declines_the_computer_that_asks(cx: &mut TestAppContext) {
        let (to_core, core, _presenter, mut window) = the_desk_asked_by_air(cx);
        let seen = core.presenter.count();

        press_keys(cx, &mut window, "escape");

        let declined = core
            .presenter
            .wait_for_after(seen, "the ask gone", |snapshot| snapshot.pairing.is_none());
        assert!(
            declined
                .desk
                .iter()
                .all(|on_desk| on_desk.computer.id != air().id),
            "air is not placed"
        );
        let _ = core.quit(&to_core);
    }

    #[saseon::test]
    fn tab_stays_inside_the_pairing_dialog(cx: &mut TestAppContext) {
        let (to_core, core, _presenter, mut window) = the_desk_asked_by_air(cx);

        press_keys(cx, &mut window, "tab");
        press_keys(cx, &mut window, "1");
        assert_eq!(
            code_typed(&mut window).as_deref(),
            Some(""),
            "Decline has the focus"
        );
        press_keys(cx, &mut window, "tab");
        press_keys(cx, &mut window, "1");

        assert_eq!(code_typed(&mut window).as_deref(), Some("1"));
        let _ = core.quit(&to_core);
    }
}
