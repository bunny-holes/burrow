//! The stories of this app, in one window. Debug builds only; the bin reads `--library` and opens it. A `shared` View
//! shows in every state it has, a slice View in the states it can be placed in.

use burrow_domain::{
    Cell, ComputerId, InputStatus, Mark, NetworkId, NoticeKind, Os, PairingCode, PlaceId,
    PlaceName, Toward,
};
use saseon::Disableable as _;
use saseon::IconName;
use saseon::WindowBorder;
use saseon::button::ButtonVariant;
use saseon::dialog::AlertDialog;
use saseon::input::InputState;
use saseon::live_picture::{LivePicture, LivePictureState, Picture, Tile};
use saseon::notification::Notification;
use saseon::switch::Switch;
use saseon::theme::Theme;
use saseon::tooltip::TooltipLabel;
use saseon::{
    AnyElement, App, AppContext, Bounds, Context, InteractiveElement, IntoElement, ParentElement,
    Pixels, Render, RenderOnce, SharedString, Size, StatefulInteractiveElement, Styled, Window,
    WindowBounds, WindowOptions, div, px, size,
};

use crate::app::motion;
use crate::app::theme;
use crate::app::window::{
    At, ListActions, PlaceButtonView, PlaceForm, PlaceListView, PlaceRow, PlacesState,
};
use crate::app::window::{
    DESK_SIZE, HoldCursorView, NO_DESK_WIDTH, NoDeskView, Page, RunActions, RunLook, Running,
    SharingState, TabsActions, TabsView, ToolbarFacts, ToolbarState, ToolbarView, WindowActions,
    WindowView,
};
use crate::pages::debug::{
    ComputerLink, DebugActions, DebugComputer, DebugFacts, DebugState, DebugView, debug_border,
    debug_window_size,
};
use crate::pages::desk::{
    AccessState, AccessView, AirDropNoticeView, BoardCardState, BoardPicking, BoardState,
    BoardView, CardLook, ElsewhereActions, ElsewhereState, ElsewhereView, FarGroup, FarState,
    InspectorState, InspectorView, JoinLook, JoinState, LockScreen, NoticeCardActions,
    NoticeCardState, NoticeCardView, NoticeMotion, OutsideState, OutsideView, PairingDialogActions,
    PairingDialogState, PairingDialogView, PairingHintState, PairingHintView, PermissionsState,
    PermissionsView, RemoteDesktopOffer, RemoteDesktopOffersView, RemoteDesktopState,
    RemoteDesktopSwitch, RemoteDesktopView, ShelfActions, ShelfCardLook, ShelfCardState,
    ShelfState, ShelfView, SshOffer, TailscaleState, ToastNews, code_field, toast as answer,
};
use crate::pages::log::{LogLevel, LogLine, LogState, LogView};
use crate::pages::remote_screen::{
    SignInActions, SignInState, SignInView, StripActions, StripState, StripView, told,
};
use crate::pages::settings::{PortLook, SettingsState, SettingsView};
use crate::shared::logo::logo;

/// The width of the draft's left column on a 1600-pixel-wide page, in pixels, which the board and the shelf fill. Their
/// stories are drawn this wide.
const DRAFT_DESK_WIDTH: f32 = 914.;

/// The width of the draft's inspector, which is fixed.
const DRAFT_INSPECTOR_WIDTH: f32 = 260.;

/// The width of the draft's toolbar on a 1600-pixel-wide page: the window's width less its two 1px sides.
const DRAFT_TOOLBAR_WIDTH: f32 = 1310.;

/// The width of the draft's Settings and Log pages on a 1600-pixel-wide page: the window's panel, 1246px, less 24px of
/// padding on each side.
const DRAFT_PAGE_WIDTH: f32 = 1198.;

/// The width of the draft's Remote Desktop window: 1120px less its two 1px sides.
const DRAFT_REMOTE_WIDTH: f32 = 1118.;

/// The width of the draft's list of places, and of the form that names one, inside its dialog.
const DRAFT_PLACES_WIDTH: f32 = 388.;
const DRAFT_PLACE_FORM_WIDTH: f32 = 438.;

/// The height of the draft's panel row, which the tab strip runs down.
const DRAFT_PANEL_HEIGHT: f32 = 682.;

/// Where a story stands, as in the draft: a part at its own size or at the width the draft's window gives it, both on
/// the window's panel; or the whole window, at its size on the page's ground.
#[derive(Clone, Copy)]
enum StoryFrame {
    Own,
    Draft(f32),
    Window,
}

struct Story {
    key: &'static str,
    title: &'static str,
    frame: StoryFrame,
    /// Where the pointer rests, in the story's own coordinates, when its picture is taken: to show the hover look
    /// beside the draft's. `None` keeps it off the story.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "only the tests that keep the look, the pictures and the text snapshots, read it"
        )
    )]
    pointer: Option<(f32, f32)>,
    view: fn(&Theme) -> AnyElement,
}

/// Every story, in the order the window draws them.
const STORIES: [Story; 109] = [
    Story {
        key: "window",
        title: "Window: the frame and its rows, with the toolbar sharing and an empty panel",
        frame: StoryFrame::Window,
        pointer: None,
        view: window,
    },
    Story {
        key: "window-minimize-hover",
        title: "Window: the pointer on Minimize lights its key and shows its name",
        frame: StoryFrame::Window,
        // The centre of saseon's Minimize key on a Mac, second from the left.
        pointer: Some((68., 21.)),
        view: window,
    },
    Story {
        key: "window-debug-open",
        // The draft's debug window covers its footer, so there is no picture to put beside this one.
        title: "Window: the debug window open, its footer button pressed",
        frame: StoryFrame::Window,
        pointer: None,
        view: window_debug_open,
    },
    Story {
        key: "window-pairing",
        title: "Window: a computer asks to pair, its dialog over the veil",
        frame: StoryFrame::Window,
        pointer: None,
        view: window_pairing,
    },
    Story {
        key: "window-toast",
        title: "Window: a toast over the bottom of the window",
        frame: StoryFrame::Window,
        pointer: None,
        view: window_toast,
    },
    Story {
        key: "no-desk",
        // The draft has no such window, so there is no picture to put beside this one.
        title: "No desk: why it cannot be shown, under the strip saseon draws",
        frame: StoryFrame::Draft(NO_DESK_WIDTH),
        pointer: None,
        view: no_desk,
    },
    Story {
        key: "toolbar-sharing",
        title: "Toolbar: sharing, at the width the draft's window gives it",
        frame: StoryFrame::Draft(DRAFT_TOOLBAR_WIDTH),
        pointer: None,
        view: toolbar_sharing,
    },
    Story {
        key: "toolbar-no-access",
        title: "Toolbar: sharing before the OS lets Burrow use the mouse and keyboard",
        frame: StoryFrame::Draft(DRAFT_TOOLBAR_WIDTH),
        pointer: None,
        view: toolbar_no_access,
    },
    Story {
        key: "toolbar-stopped",
        title: "Toolbar: stopped, after the draft's button is held",
        frame: StoryFrame::Draft(DRAFT_TOOLBAR_WIDTH),
        pointer: None,
        view: toolbar_stopped,
    },
    Story {
        key: "tabs-desk",
        title: "Tabs: the Desk page open",
        frame: StoryFrame::Own,
        pointer: None,
        view: tabs_desk,
    },
    Story {
        key: "tabs-settings",
        title: "Tabs: the Settings page open, computers waiting on the shelf",
        frame: StoryFrame::Own,
        pointer: None,
        view: tabs_settings,
    },
    Story {
        key: "tabs-hover",
        title: "Tabs: the pointer on Settings while the Desk page is open",
        frame: StoryFrame::Own,
        // Halfway across the strip, halfway down Settings after the top padding, Desk and the gap.
        pointer: Some((32., 16. + 48. + 4. + 24.)),
        view: tabs_desk,
    },
    Story {
        key: "tip",
        title: "Tip: the name of a toolbar fact, as Latency shows it",
        frame: StoryFrame::Own,
        pointer: None,
        view: tip,
    },
    Story {
        key: "board",
        title: "Board: the draft's three computers",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        pointer: None,
        view: board,
    },
    Story {
        key: "board-dragging",
        title: "Dragging desk-pc over thinkpad",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        pointer: None,
        view: board_dragging,
    },
    Story {
        key: "board-down",
        title: "Board: a join down, live and measured",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        pointer: None,
        view: board_down,
    },
    Story {
        key: "board-pairing",
        title: "Board: a computer waiting for its code, and one arranged on the other computer",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        pointer: None,
        view: board_pairing,
    },
    Story {
        key: "board-disagree",
        title: "Board: the desks disagree, since an old key holds the cell the new one asks for",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        pointer: None,
        view: board_disagree,
    },
    Story {
        key: "desk-hint-pairing",
        title: "Hint: the code to type on the computer that waits",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        pointer: None,
        view: desk_hint_pairing,
    },
    Story {
        key: "desk-hint-disagree",
        title: "Desk hint: another computer stands where the one that arranges the two puts this one",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        pointer: None,
        view: desk_hint_disagree,
    },
    Story {
        key: "desk-hint-disagree-there",
        title: "Desk hint: on the computer this one arranges, another stands where this one belongs",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        pointer: None,
        view: desk_hint_disagree_there,
    },
    Story {
        key: "board-picking",
        title: "Board: placing air-13, free cells take it, filled ones are hatched",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        pointer: None,
        view: board_picking,
    },
    Story {
        key: "board-picking-taken",
        title: "Board: placing air-13, the pointer on studio-mac's filled cell",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        // The middle of the board's cell C2, where studio-mac stands: half of the board's width across and half of its
        // height down, which is 36 to 80 of its width.
        pointer: Some((DRAFT_DESK_WIDTH / 2., DRAFT_DESK_WIDTH * 36. / 80. / 2.)),
        view: board_picking,
    },
    Story {
        key: "permissions-on",
        title: "Desk: both input permissions on here, a quiet row",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: |_| permissions(Some(InputStatus::Allowed)),
    },
    Story {
        key: "permissions-checking",
        title: "Desk: sharing has just started and the system has not answered yet",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: |_| permissions(Some(InputStatus::Checking)),
    },
    Story {
        key: "permissions-stopped",
        title: "Desk: sharing is stopped, so nothing is checked",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: |_| permissions(None),
    },
    Story {
        key: "permissions-missing-both",
        title: "Desk: both input permissions missing here",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: |_| permissions(Some(InputStatus::MissingBoth)),
    },
    Story {
        key: "permissions-missing-input-monitoring",
        title: "Desk: Input Monitoring missing here, Accessibility on",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: |_| permissions(Some(InputStatus::MissingInputMonitoring)),
    },
    Story {
        key: "permissions-unavailable",
        title: "Desk: both permissions on, but input could not start here",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: |_| permissions(Some(InputStatus::Unavailable)),
    },
    Story {
        key: "access-there",
        title: "Desk: Input Monitoring missing on air-13",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: |_| {
            AccessView {
                state: AccessState {
                    computer: "air-13".into(),
                    status: InputStatus::MissingInputMonitoring,
                },
            }
            .into_any_element()
        },
    },
    Story {
        key: "inspector",
        title: "Inspector: desk-pc, connected",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: inspector,
    },
    Story {
        key: "inspector-airdrop",
        title: "Inspector: AirDrop is discoverable on a Wi-Fi connection",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: |_| inspector_airdrop(true),
    },
    Story {
        key: "inspector-airdrop-hidden",
        title: "Inspector: no AirDrop notice",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: |_| inspector_airdrop(false),
    },
    Story {
        key: "inspector-this-computer",
        title: "Inspector: this computer",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: inspector_this_computer,
    },
    Story {
        key: "inspector-lock-screen",
        title: "Inspector: this computer, whose lock screen other computers cannot use",
        frame: StoryFrame::Own,
        pointer: None,
        view: inspector_lock_screen,
    },
    Story {
        key: "inspector-arranged",
        title: "Inspector: a computer arranged on the other, whose Remove ends the pairing",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: inspector_arranged,
    },
    Story {
        key: "inspector-ssh",
        title: "Inspector: a computer waiting for its code, which Pair over SSH can pair instead",
        frame: StoryFrame::Own,
        pointer: None,
        view: inspector_ssh,
    },
    Story {
        key: "inspector-unheard",
        title: "Inspector: a computer not heard any more, which Remove takes off",
        frame: StoryFrame::Own,
        pointer: None,
        view: inspector_unheard,
    },
    Story {
        key: "remote-desktop-off",
        title: "Remote Desktop: off, which can be turned on from here",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: remote_desktop_off,
    },
    Story {
        key: "remote-desktop-turning-on",
        title: "Remote Desktop: being turned on",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: remote_desktop_turning_on,
    },
    Story {
        key: "remote-desktop-on",
        title: "Remote Desktop: on",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: remote_desktop_on,
    },
    Story {
        key: "remote-desktop-held-off",
        title: "Remote Desktop: held off by a policy",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: remote_desktop_held_off,
    },
    Story {
        key: "remote-desktop-home",
        title: "Remote Desktop: Windows Home has none",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: remote_desktop_home,
    },
    Story {
        key: "remote-desktop-unreadable",
        title: "Remote Desktop: its settings could not be read",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: remote_desktop_unreadable,
    },
    Story {
        key: "remote-screen",
        title: "Remote screen: what the other computer shows, whole",
        frame: StoryFrame::Draft(DRAFT_REMOTE_WIDTH),
        pointer: None,
        view: remote_screen,
    },
    Story {
        key: "remote-strip",
        title: "Remote screen: the strip",
        frame: StoryFrame::Draft(DRAFT_REMOTE_WIDTH),
        pointer: None,
        view: remote_strip,
    },
    Story {
        key: "remote-strip-sent",
        title: "Remote screen: Ctrl+Alt+Del sent, at its actual size",
        frame: StoryFrame::Draft(DRAFT_REMOTE_WIDTH),
        pointer: None,
        view: remote_strip_sent,
    },
    Story {
        key: "remote-strip-away",
        title: "Remote screen: not reachable, before anybody signed in",
        frame: StoryFrame::Draft(DRAFT_REMOTE_WIDTH),
        pointer: None,
        view: remote_strip_away,
    },
    Story {
        key: "remote-sign-in",
        title: "Remote screen: who signs in",
        frame: StoryFrame::Draft(DRAFT_REMOTE_WIDTH),
        pointer: None,
        view: remote_sign_in,
    },
    Story {
        key: "remote-sign-in-refused",
        title: "Remote screen: the password was wrong",
        frame: StoryFrame::Draft(DRAFT_REMOTE_WIDTH),
        pointer: None,
        view: remote_sign_in_refused,
    },
    Story {
        key: "remote-signing-in",
        title: "Remote screen: signing in",
        frame: StoryFrame::Draft(DRAFT_REMOTE_WIDTH),
        pointer: None,
        view: remote_signing_in,
    },
    Story {
        key: "remote-told",
        title: "Remote screen: how to get the keyboard back",
        frame: StoryFrame::Draft(DRAFT_REMOTE_WIDTH),
        pointer: None,
        view: remote_told,
    },
    Story {
        key: "remote-desktop-offers",
        title: "Desk: the Windows computers whose screen can be opened, whichever card is chosen",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: remote_desktop_offers,
    },
    Story {
        key: "remote-desktop-not-connected",
        title: "Remote Desktop: not known of a computer not connected",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: remote_desktop_not_connected,
    },
    Story {
        key: "shelf-empty",
        title: "Shelf: nothing heard yet",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        pointer: None,
        view: shelf_empty,
    },
    Story {
        key: "shelf-three",
        title: "Shelf: the draft's two new computers and one ignored",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        pointer: None,
        view: shelf_three,
    },
    Story {
        key: "shelf-hover",
        title: "Shelf: the pointer on air-13's Ignore button",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        // The middle of air-13's Ignore button. A Draft frame adds nothing round its story, so the story's origin is the
        // shelf's: the button stands 62.19px across and 107.22px down (the 28px square is the first card's, under it),
        // and its middle is half of 28px more.
        pointer: Some((62.19 + 14., 107.22 + 14.)),
        view: shelf_three,
    },
    Story {
        key: "shelf-picking",
        title: "Shelf: air-13's Place pressed, choosing its cell",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        pointer: None,
        view: shelf_picking,
    },
    Story {
        key: "shelf-placed",
        title: "Shelf: air-13 just placed",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        pointer: None,
        view: shelf_placed,
    },
    Story {
        key: "shelf-seven",
        title: "Shelf: seven computers, past the five cells, scrolling sideways",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        pointer: None,
        view: shelf_seven,
    },
    Story {
        key: "settings",
        title: "Settings: the draft's values",
        frame: StoryFrame::Draft(DRAFT_PAGE_WIDTH),
        pointer: None,
        view: settings,
    },
    Story {
        key: "settings-manual",
        title: "Settings: a manual port, and the clipboard not shared",
        frame: StoryFrame::Draft(DRAFT_PAGE_WIDTH),
        pointer: None,
        view: settings_manual,
    },
    Story {
        key: "settings-empty",
        title: "Settings: what the app shows while the core has no settings",
        frame: StoryFrame::Draft(DRAFT_PAGE_WIDTH),
        pointer: None,
        view: settings_empty,
    },
    Story {
        key: "log",
        title: "Log: the draft's nine lines",
        frame: StoryFrame::Draft(DRAFT_PAGE_WIDTH),
        pointer: None,
        view: log,
    },
    Story {
        key: "log-empty",
        title: "Log: what the app shows while the core keeps no log",
        frame: StoryFrame::Draft(DRAFT_PAGE_WIDTH),
        pointer: None,
        view: log_empty,
    },
    Story {
        key: "debug",
        title: "Debug window: the draft's two computers and its facts",
        frame: StoryFrame::Own,
        pointer: None,
        view: debug,
    },
    Story {
        key: "debug-measuring",
        title: "Debug window: a computer connected before its first round trip, which the draft does not show",
        frame: StoryFrame::Own,
        pointer: None,
        view: debug_measuring,
    },
    Story {
        key: "debug-empty",
        title: "Debug window: before the core gives it anything",
        frame: StoryFrame::Own,
        pointer: None,
        view: debug_empty,
    },
    Story {
        key: "switches",
        title: "Switch and option: off, on, and dimmed",
        frame: StoryFrame::Own,
        pointer: None,
        view: switches,
    },
    Story {
        key: "notice-found",
        title: "Notice: a computer found nearby, at its own size",
        frame: StoryFrame::Own,
        pointer: None,
        view: notice_found,
    },
    Story {
        key: "notice-found-several",
        title: "Notice: several computers found nearby at once, at its own size",
        frame: StoryFrame::Own,
        pointer: None,
        view: notice_found_several,
    },
    Story {
        key: "notice-connected",
        title: "Notice: a computer on the desk connected, at its own size",
        frame: StoryFrame::Own,
        pointer: None,
        view: notice_connected,
    },
    Story {
        key: "notice-disconnected",
        title: "Notice: a computer on the desk dropped off, at its own size",
        frame: StoryFrame::Own,
        pointer: None,
        view: notice_disconnected,
    },
    Story {
        key: "notice-clipboard",
        title: "Notice: a clipboard too big to share",
        frame: StoryFrame::Own,
        pointer: None,
        view: notice_clipboard,
    },
    Story {
        key: "notice-pairing-asked",
        title: "Notice: a computer asks to pair",
        frame: StoryFrame::Own,
        pointer: None,
        view: notice_pairing_asked,
    },
    Story {
        key: "notice-pairing-ended",
        title: "Notice: a computer ended the pairing",
        frame: StoryFrame::Own,
        pointer: None,
        view: notice_pairing_ended,
    },
    Story {
        key: "hold-cursor",
        title: "Hold cursor: the pointer resting on a hold button",
        frame: StoryFrame::Own,
        pointer: None,
        view: hold_cursor,
    },
    Story {
        key: "hold-cursor-held",
        title: "Hold cursor: a hold button held for half its time",
        frame: StoryFrame::Own,
        pointer: None,
        view: hold_cursor_held,
    },
    Story {
        key: "toast",
        title: "Toast: the port changed to Auto, as the draft answers it",
        frame: StoryFrame::Own,
        pointer: None,
        view: toast,
    },
    Story {
        key: "toast-declined",
        title: "Toast: the computer placed here declined",
        frame: StoryFrame::Own,
        pointer: None,
        view: toast_declined,
    },
    Story {
        key: "toast-arranged",
        title: "Toast: a card pressed that the other computer arranges",
        frame: StoryFrame::Own,
        pointer: None,
        view: toast_arranged,
    },
    Story {
        key: "toast-paired-over-ssh",
        title: "Toast: paired over SSH",
        frame: StoryFrame::Own,
        pointer: None,
        view: toast_paired_over_ssh,
    },
    Story {
        key: "toast-ssh-failed",
        title: "Toast: SSH could not sign in without asking",
        frame: StoryFrame::Own,
        pointer: None,
        view: toast_ssh_failed,
    },
    Story {
        key: "ask",
        title: "Ask: changing the port",
        frame: StoryFrame::Own,
        pointer: None,
        view: ask,
    },
    Story {
        key: "ask-remove",
        title: "Ask: removing a computer",
        frame: StoryFrame::Own,
        pointer: None,
        view: ask_remove,
    },
    Story {
        key: "ask-remove-unheard",
        title: "Ask: removing a computer not heard any more",
        frame: StoryFrame::Own,
        pointer: None,
        view: ask_remove_unheard,
    },
    Story {
        key: "toast-remote-desktop-not-on",
        title: "Toast: Remote Desktop could not be turned on",
        frame: StoryFrame::Own,
        pointer: None,
        view: toast_remote_desktop_not_on,
    },
    Story {
        key: "ask-turn-on-remote-desktop",
        title: "Ask: turning on Remote Desktop to a computer",
        frame: StoryFrame::Own,
        pointer: None,
        view: ask_turn_on_remote_desktop,
    },
    Story {
        key: "ask-pair-over-ssh",
        title: "Ask: pairing a computer over SSH",
        frame: StoryFrame::Own,
        pointer: None,
        view: ask_pair_over_ssh,
    },
    Story {
        key: "ask-trust-key",
        title: "Ask: trusting a pasted key",
        frame: StoryFrame::Own,
        pointer: None,
        view: ask_trust_key,
    },
    Story {
        key: "pairing",
        title: "Pairing: a computer asks, nothing typed yet",
        frame: StoryFrame::Own,
        pointer: None,
        view: pairing,
    },
    Story {
        key: "pairing-typed",
        title: "Pairing: four digits typed",
        frame: StoryFrame::Own,
        pointer: None,
        view: pairing_typed,
    },
    Story {
        key: "pairing-wrong",
        title: "Pairing: after a wrong code",
        frame: StoryFrame::Own,
        pointer: None,
        view: pairing_wrong,
    },
    Story {
        key: "pairing-namesake",
        title: "Pairing: a computer of the same name stands on the desk with another key",
        frame: StoryFrame::Own,
        pointer: None,
        view: pairing_namesake,
    },
    Story {
        key: "pairing-namesake-replacing",
        title: "Pairing: the user said the one that asks replaces the old one",
        frame: StoryFrame::Own,
        pointer: None,
        view: pairing_namesake_replacing,
    },
    Story {
        key: "logo",
        title: "Logo: the title bar's 20px and a large 64px",
        frame: StoryFrame::Own,
        pointer: None,
        view: logos,
    },
    Story {
        key: "toolbar-place",
        title: "Toolbar: at a place",
        frame: StoryFrame::Draft(DRAFT_TOOLBAR_WIDTH),
        pointer: None,
        view: toolbar_place,
    },
    Story {
        key: "place-outside",
        title: "Place: outside of every one",
        frame: StoryFrame::Own,
        pointer: None,
        view: place_outside,
    },
    Story {
        key: "place-checking",
        title: "Place: which network this is, is being found out",
        frame: StoryFrame::Own,
        pointer: None,
        view: place_checking,
    },
    Story {
        key: "places",
        title: "Places: the list, at one of them",
        frame: StoryFrame::Draft(DRAFT_PLACES_WIDTH),
        pointer: None,
        view: places_here,
    },
    Story {
        key: "places-outside",
        title: "Places: the list, on a network of none",
        frame: StoryFrame::Draft(DRAFT_PLACES_WIDTH),
        pointer: None,
        view: places_outside,
    },
    Story {
        key: "places-none",
        title: "Places: no list yet, on a network that cannot be told",
        frame: StoryFrame::Draft(DRAFT_PLACES_WIDTH),
        pointer: None,
        view: places_none,
    },
    Story {
        key: "place-form",
        title: "Places: what this network is asked to be",
        frame: StoryFrame::Draft(DRAFT_PLACE_FORM_WIDTH),
        pointer: None,
        view: place_form,
    },
    Story {
        key: "place-form-existing",
        title: "Places: one more network of a place there is",
        frame: StoryFrame::Draft(DRAFT_PLACE_FORM_WIDTH),
        pointer: None,
        view: place_form_existing,
    },
    Story {
        key: "outside",
        title: "Desk: outside, in the board's room",
        frame: StoryFrame::Draft(DRAFT_DESK_WIDTH),
        pointer: None,
        view: outside_desk,
    },
    Story {
        key: "elsewhere",
        title: "Desk: the paired computers of other places",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: elsewhere,
    },
    Story {
        key: "elsewhere-tailscale-off",
        title: "Desk: other places while Tailscale is off here",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: elsewhere_tailscale_off,
    },
    Story {
        key: "elsewhere-outside",
        title: "Desk: what makes this network a place",
        frame: StoryFrame::Draft(DRAFT_INSPECTOR_WIDTH),
        pointer: None,
        view: elsewhere_outside,
    },
    Story {
        key: "inspector-elsewhere",
        title: "Inspector: a computer of another place",
        frame: StoryFrame::Own,
        pointer: None,
        view: inspector_elsewhere,
    },
];

/// A computer sample: card ids differ between stories, so no two cards in the window share an element id.
type Sample = (&'static str, &'static str, Os, ShelfCardLook);

/// The draft's own sample shelf: two computers just found and one that was ignored.
const THREE: [Sample; 3] = [
    ("air", "air-13", Os::Mac, ShelfCardLook::New),
    ("surface", "surface-7", Os::Windows, ShelfCardLook::New),
    ("kiosk", "kiosk-02", Os::Windows, ShelfCardLook::Ignored),
];

/// The draft's shelf after air-13 is placed on the board.
const PLACED: [Sample; 3] = [
    ("placed-air", "air-13", Os::Mac, ShelfCardLook::Placed),
    (
        "placed-surface",
        "surface-7",
        Os::Windows,
        ShelfCardLook::New,
    ),
    (
        "placed-kiosk",
        "kiosk-02",
        Os::Windows,
        ShelfCardLook::Ignored,
    ),
];

const SEVEN: [Sample; 7] = [
    ("seven-studio", "studio-mac", Os::Mac, ShelfCardLook::New),
    ("seven-air", "air-13", Os::Mac, ShelfCardLook::New),
    ("seven-desk", "desk-pc", Os::Windows, ShelfCardLook::New),
    ("seven-thinkpad", "thinkpad", Os::Linux, ShelfCardLook::New),
    ("seven-pi", "pi-zero", Os::Linux, ShelfCardLook::New),
    ("seven-loft", "loft-pc", Os::Windows, ShelfCardLook::Ignored),
    ("seven-den", "den-mac", Os::Mac, ShelfCardLook::New),
];

/// The Library window's size: the width of the window story and 24px on each side of it.
const LIBRARY_SIZE: Size<Pixels> = size(px(1400.), px(900.));

/// Registers the fonts and opens the Library window, at a size that shows the window story whole. The frame comes with
/// the system.
pub fn open_library(cx: &mut App) {
    saseon::init(cx);
    motion::follow_the_system(cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            LIBRARY_SIZE,
            cx,
        ))),
        ..WindowOptions::default()
    };
    cx.open_window(options, |window, cx| {
        Theme::sync_system_appearance(theme::SCHEME, None, window, cx);
        cx.new(|cx| {
            motion::read_again_on_return(window, cx);
            Library
        })
    })
    .detach();
}

struct Library;

/// The keys of the Library's window, which has no saseon root to move the focus on Tab, so Burrow's keys do.
pub(crate) const LIBRARY_KEYS: &str = "Library";

impl Render for Library {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        div()
            .key_context(LIBRARY_KEYS)
            .size_full()
            .bg(theme.ground())
            .child(
                div().id("library").size_full().overflow_y_scroll().child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(28.))
                        .p(px(24.))
                        .children(STORIES.iter().map(|story| self::story(story, &theme))),
                ),
            )
    }
}

/// A View under a title. The key scopes the View's element ids to its story.
fn story(story: &'static Story, theme: &Theme) -> impl IntoElement {
    div()
        .id(story.key)
        .debug_selector(|| story.key.to_owned())
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme.ink())
                .child(story.title),
        )
        .child(framed(story, theme))
}

/// A story's View where the draft puts it: a part on the window's panel, with no padding, so a picture of it is the
/// size of the part; the window on the page's ground, at its own size.
fn framed(story: &Story, theme: &Theme) -> impl IntoElement {
    let frame = match story.frame {
        StoryFrame::Own => div().bg(theme.panel()).self_start(),
        StoryFrame::Draft(width) => div().bg(theme.panel()).w(px(width)),
        StoryFrame::Window => div()
            .bg(theme.ground())
            .w(DESK_SIZE.width)
            .h(DESK_SIZE.height),
    };
    frame.child((story.view)(theme))
}

fn window_actions() -> WindowActions {
    WindowActions {
        on_close: Box::new(|_, _, _| {}),
        on_select_page: Box::new(|_, _, _| {}),
        on_toggle_debug: Box::new(|_, _, _| {}),
        run: RunActions::idle(),
    }
}

/// The desk window as it stands on the screen: the view in the edge saseon's root draws round it.
fn desk_window(view: WindowView) -> AnyElement {
    WindowBorder::new()
        .maximized(false)
        .child(view)
        .into_any_element()
}

fn window(_: &Theme) -> AnyElement {
    desk_window(WindowView::new(window_actions(), sharing_toolbar(), div()))
}

fn window_debug_open(_: &Theme) -> AnyElement {
    desk_window(WindowView::new(window_actions(), sharing_toolbar(), div()).debug_open(true))
}

fn toolbar_sharing(_: &Theme) -> AnyElement {
    ToolbarView::new(sharing_toolbar(), RunActions::idle()).into_any_element()
}

fn toolbar_no_access(_: &Theme) -> AnyElement {
    ToolbarView::new(no_access_toolbar(), RunActions::idle()).into_any_element()
}

fn toolbar_stopped(_: &Theme) -> AnyElement {
    ToolbarView::new(stopped_toolbar(), RunActions::idle()).into_any_element()
}

/// The draft's two places. This computer is at the office, or on a network of neither.
fn sample_places(at: At) -> PlacesState {
    let is_here = matches!(at, At::Here { .. });
    let row = |id, name: &str, mark, networks, computers: &'static str, is_here| PlaceRow {
        id: PlaceId::new(id),
        name: PlaceName::from_typed(name).expect("a sample name has letters"),
        mark,
        networks,
        computers: computers.into(),
        is_here,
    };
    PlacesState {
        at,
        places: vec![
            row(1, "Office", Mark::Steps, 2, "desk-pc, thinkpad", is_here),
            row(
                2,
                "Home",
                Mark::Ears,
                1,
                "surface-7, kiosk, thinkpad",
                false,
            ),
        ],
        suggested: Mark::Peak,
    }
}

fn sample_network() -> NetworkId {
    NetworkId::from_hash([7; NetworkId::LENGTH])
}

fn at_the_office() -> At {
    At::Here {
        name: "Office".into(),
        mark: Mark::Steps,
        network: sample_network(),
    }
}

fn outside_now() -> At {
    At::Outside {
        network: Some(sample_network()),
    }
}

fn toolbar_place(_: &Theme) -> AnyElement {
    ToolbarView::new(sharing_toolbar(), RunActions::idle())
        .place(PlaceButtonView::new(&sample_places(at_the_office())))
        .into_any_element()
}

fn place_outside(_: &Theme) -> AnyElement {
    PlaceButtonView::new(&sample_places(outside_now())).into_any_element()
}

fn place_checking(_: &Theme) -> AnyElement {
    PlaceButtonView::new(&sample_places(At::Between)).into_any_element()
}

fn place_list(state: PlacesState) -> AnyElement {
    PlaceListView {
        state,
        actions: ListActions {
            forget_network: Box::new(|_, _, _| {}),
            add_network: Box::new(|_, _, _| {}),
            rename: Box::new(|_, _, _| {}),
            delete: Box::new(|_, _, _| {}),
        },
    }
    .into_any_element()
}

fn places_here(_: &Theme) -> AnyElement {
    place_list(sample_places(at_the_office()))
}

fn places_outside(_: &Theme) -> AnyElement {
    place_list(sample_places(outside_now()))
}

fn places_none(_: &Theme) -> AnyElement {
    place_list(PlacesState {
        places: Vec::new(),
        ..sample_places(At::Outside { network: None })
    })
}

/// The form that asks what this network is, which keeps what is typed in it.
#[derive(IntoElement)]
struct NamingAPlace {
    existing: bool,
}

impl RenderOnce for NamingAPlace {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        window.use_keyed_state(
            ("story-place-form", usize::from(self.existing)),
            cx,
            |window, cx| PlaceForm::sample(sample_places(outside_now()), self.existing, window, cx),
        )
    }
}

fn place_form(_: &Theme) -> AnyElement {
    NamingAPlace { existing: false }.into_any_element()
}

fn place_form_existing(_: &Theme) -> AnyElement {
    NamingAPlace { existing: true }.into_any_element()
}

fn outside_desk(_: &Theme) -> AnyElement {
    OutsideView {
        state: OutsideState {
            heading: "Nothing is shared on this network".into(),
            why: "It is not one of your places. Make it one, and the computers here can share."
                .into(),
        },
    }
    .into_any_element()
}

fn elsewhere_as(state: ElsewhereState) -> AnyElement {
    ElsewhereView {
        state,
        actions: ElsewhereActions {
            select: Box::new(|_, _, _| {}),
            make_a_place: Box::new(|_, _, _| {}),
        },
    }
    .into_any_element()
}

fn elsewhere(_: &Theme) -> AnyElement {
    let far = |id: &str, name: &'static str, (is_reached, reach), is_selected| FarState {
        id: ComputerId::from_claim(id).expect("a sample id is letters"),
        name: name.into(),
        is_reached,
        reach: SharedString::new_static(reach),
        is_selected,
    };
    let groups = vec![
        FarGroup {
            place: Some(("Home".into(), Mark::Ears)),
            computers: vec![
                far(
                    "surface",
                    "surface-7",
                    (true, "Tailscale \u{b7} 18 ms"),
                    false,
                ),
                far("kiosk", "kiosk", (false, "Not answering"), true),
                far(
                    "thinkpad",
                    "thinkpad",
                    (true, "Nearby, on the shelf"),
                    false,
                ),
            ],
        },
        FarGroup {
            place: None,
            computers: vec![far("old", "old-mini", (false, "Not reachable"), false)],
        },
    ];
    elsewhere_as(ElsewhereState::Computers {
        groups,
        tailscale: Some(TailscaleState {
            status: "On".into(),
            note: "Not found yet: old-mini. Have it at one place with this computer once, with Tailscale on both."
                .into(),
            is_on: true,
        }),
    })
}

fn elsewhere_tailscale_off(_: &Theme) -> AnyElement {
    elsewhere_as(ElsewhereState::Computers {
        groups: vec![FarGroup {
            place: Some(("Home".into(), Mark::Ears)),
            computers: vec![FarState {
                id: ComputerId::from_claim("surface").expect("a sample id is letters"),
                name: "surface-7".into(),
                is_reached: false,
                reach: "Not reachable".into(),
                is_selected: false,
            }],
        }],
        tailscale: Some(TailscaleState {
            status: "Off".into(),
            note: "Until it is on, other places can\u{2019}t be reached. Sharing here goes on."
                .into(),
            is_on: false,
        }),
    })
}

fn elsewhere_outside(_: &Theme) -> AnyElement {
    elsewhere_as(ElsewhereState::Outside { can_ask: true })
}

fn inspector_elsewhere(_: &Theme) -> AnyElement {
    InspectorView::new(InspectorState {
        name: "surface-7".into(),
        os: Os::Windows,
        address: Some("100.64.0.31".into()),
        encryption: Some("TLS 1.3 \u{b7} ML-KEM".into()),
        note: Some("On the Home desk".into()),
        lock_screen: None,
        removable: true,
        key: sample_key("91f0 6c2b e730 a85d"),
        ssh: None,
    })
    .on_copy_key(|_, _, _| {})
    .on_paste_key(|_, _, _| {})
    .on_remove(|_, _, _| {})
    .into_any_element()
}

fn tabs_desk(_: &Theme) -> AnyElement {
    tabs(Page::Desk, false)
}

/// The draft's demo has new computers on the shelf, so its Settings picture carries the dot on the Desk tab.
fn tabs_settings(_: &Theme) -> AnyElement {
    tabs(Page::Settings, true)
}

/// The tab strip at the height the draft's panel row gives it.
fn tabs(open: Page, shelf_waiting: bool) -> AnyElement {
    let actions = TabsActions {
        on_select: Box::new(|_, _, _| {}),
    };
    div()
        .flex()
        .h(px(DRAFT_PANEL_HEIGHT))
        .child(TabsView::new(open, actions).shelf_waiting(shelf_waiting))
        .into_any_element()
}

fn tip(_: &Theme) -> AnyElement {
    TooltipLabel::new("Latency").into_any_element()
}

/// The toolbar of the draft's window as it opens, sharing with one of two computers. The draft's sample values live
/// only here.
fn sharing_toolbar() -> ToolbarState {
    ToolbarState {
        page: Page::Desk,
        sharing: SharingState {
            running: Running::On {
                said: "Sharing with 1 of 2".into(),
            },
            facts: ToolbarFacts {
                connected: Some("1/2".into()),
                in_control: Some("studio-mac".into()),
                latency: Some("2 ms".into()),
                port: Some("24801".into()),
                key_exchange: Some("ML-KEM".into()),
            },
        },
        run: RunLook::default(),
        run_focus: None,
    }
}

/// The draft's toolbar while sharing on a computer whose OS has not let Burrow use the mouse and keyboard yet (macOS
/// asks for Accessibility and Input Monitoring): nobody can be in control here.
fn no_access_toolbar() -> ToolbarState {
    let mut toolbar = sharing_toolbar();
    toolbar.sharing.facts.in_control = Some("No access".into());
    toolbar
}

/// The toolbar as the draft shows it once the run button is held: nobody connected, no one in control and no latency.
fn stopped_toolbar() -> ToolbarState {
    ToolbarState {
        page: Page::Desk,
        sharing: SharingState {
            running: Running::Off,
            facts: ToolbarFacts {
                connected: Some("0/2".into()),
                in_control: None,
                latency: None,
                port: Some("24801".into()),
                key_exchange: Some("ML-KEM".into()),
            },
        },
        run: RunLook::default(),
        run_focus: None,
    }
}

/// A computer of the sample boards.
fn sample_card(
    id: &str,
    name: &str,
    os: Os,
    (column, row): (u8, u8),
    look: CardLook,
    in_control: bool,
    selected: bool,
) -> BoardCardState {
    BoardCardState {
        id: ComputerId::from_claim(id).expect("the sample ids are short ASCII words and dashes"),
        name: String::from(name).into(),
        os,
        cell: Cell::new(column, row).expect("the sample cells are on the board"),
        look,
        in_control,
        selected,
        arranged_on: None,
        movable: look != CardLook::ThisComputer,
        disagrees: None,
    }
}

/// A join from the computer in this cell of the sample boards.
fn sample_join((column, row): (u8, u8), toward: Toward, look: JoinLook) -> JoinState {
    JoinState {
        from: Cell::new(column, row).expect("the sample cells are on the board"),
        toward,
        look,
    }
}

/// The draft's three computers: this one in control, one connected and chosen, one offline; the join to the one
/// connected is live and measured, the one from the offline computer is down. Their cells and ids live only here.
fn board(_: &Theme) -> AnyElement {
    BoardView::new(draft_board()).into_any_element()
}

fn board_dragging(_: &Theme) -> AnyElement {
    BoardView::new(draft_board())
        .dragging(
            ComputerId::from_claim("desk").expect("the sample id is valid"),
            Cell::new(1, 1).expect("B2 is on the board"),
        )
        .into_any_element()
}

/// This computer's two permissions as the system last told them, `None` while sharing is stopped.
fn permissions(input: Option<InputStatus>) -> AnyElement {
    PermissionsView {
        state: PermissionsState { input },
        open: std::rc::Rc::new(|_, _, _| {}),
        start_again: Box::new(|_, _, _| {}),
    }
    .into_any_element()
}

/// The draft's board while air-13 is being placed: its free cells take it and its filled ones are hatched.
fn board_picking(_: &Theme) -> AnyElement {
    BoardView::new(draft_board())
        .picking(BoardPicking::Choosing {
            name: "air-13".into(),
            on_put: Box::new(|_, _, _| {}),
        })
        .into_any_element()
}

/// The draft's three computers on its board, and the joins between them.
fn draft_board() -> BoardState {
    BoardState {
        cards: vec![
            sample_card(
                "studio",
                "studio-mac",
                Os::Mac,
                (2, 1),
                CardLook::ThisComputer,
                true,
                false,
            ),
            sample_card(
                "desk",
                "desk-pc",
                Os::Windows,
                (3, 1),
                CardLook::Connected,
                false,
                true,
            ),
            sample_card(
                "thinkpad",
                "thinkpad",
                Os::Windows,
                (1, 1),
                CardLook::Offline,
                false,
                false,
            ),
        ],
        joins: vec![
            sample_join(
                (2, 1),
                Toward::Right,
                JoinLook::Live {
                    latency_ms: Some(2),
                },
            ),
            sample_join((1, 1), Toward::Right, JoinLook::Down),
        ],
    }
}

/// The draft has no join down in its sample; this one shows how a live, measured join looks between two rows. It has no
/// picture beside it.
fn board_down(_: &Theme) -> AnyElement {
    BoardView::new(BoardState {
        cards: vec![
            sample_card(
                "studio",
                "studio-mac",
                Os::Mac,
                (2, 1),
                CardLook::ThisComputer,
                true,
                false,
            ),
            sample_card(
                "desk",
                "desk-pc",
                Os::Windows,
                (2, 2),
                CardLook::Connected,
                false,
                true,
            ),
        ],
        joins: vec![sample_join(
            (2, 1),
            Toward::Down,
            JoinLook::Live {
                latency_ms: Some(3),
            },
        )],
    })
    .into_any_element()
}

fn inspector(_: &Theme) -> AnyElement {
    InspectorView::new(InspectorState {
        name: "desk-pc".into(),
        os: Os::Windows,
        address: Some("192.168.0.21".into()),
        encryption: Some("TLS 1.3 \u{b7} ML-KEM".into()),
        note: None,
        lock_screen: None,
        removable: true,
        key: sample_key("4f1c 9a20 77de 03b5"),
        ssh: None,
    })
    .on_remove(|_, _, _| {})
    .into_any_element()
}

fn inspector_airdrop(show: bool) -> AnyElement {
    let inspector = InspectorView::new(InspectorState {
        name: "Other computer".into(),
        os: Os::Windows,
        address: None,
        encryption: Some("TLS 1.3 \u{b7} ML-KEM".into()),
        note: None,
        lock_screen: None,
        removable: true,
        key: Default::default(),
        ssh: None,
    })
    .on_remove(|_, _, _| {});
    div()
        .flex()
        .flex_col()
        .gap(px(20.))
        .child(inspector)
        .children(show.then_some(AirDropNoticeView {
            open: |_: &saseon::ClickEvent, _: &mut Window, _: &mut App| {},
        }))
        .into_any_element()
}

/// The draft dims Remove for this computer, and says no link is secured to it.
fn inspector_this_computer(_: &Theme) -> AnyElement {
    InspectorView::new(InspectorState {
        name: "studio-mac".into(),
        os: Os::Mac,
        address: Some("192.168.0.12".into()),
        encryption: None,
        note: None,
        lock_screen: None,
        removable: false,
        key: sample_key("0b6e 51c3 9d82 fa47"),
        ssh: None,
    })
    .into_any_element()
}

fn inspector_lock_screen(_: &Theme) -> AnyElement {
    InspectorView::new(InspectorState {
        name: "desk-pc".into(),
        os: Os::Windows,
        address: None,
        encryption: None,
        note: None,
        lock_screen: Some(LockScreen {
            short: "Lock screen shut to others".into(),
            whole: "Only whoever is at this computer can use the lock screen, the sign-in screen and elevation prompts."
                .into(),
        }),
        removable: false,
        key: sample_key("4f1c 9a20 77de 03b5"),
        ssh: None,
    })
    .into_any_element()
}

fn shelf_empty(_: &Theme) -> AnyElement {
    ShelfView::new(ShelfState::default(), no_actions()).into_any_element()
}

fn shelf_three(_: &Theme) -> AnyElement {
    ShelfView::new(shelf_of(&THREE), no_actions()).into_any_element()
}

/// The draft's shelf after air-13's Place is pressed: its card stands in brackets and the button says Cancel.
fn shelf_picking(_: &Theme) -> AnyElement {
    let air = ComputerId::from_claim(THREE[0].0)
        .expect("the sample ids are short ASCII words and dashes");
    ShelfView::new(shelf_of(&THREE), no_actions())
        .picking(Some(air))
        .into_any_element()
}

fn shelf_placed(_: &Theme) -> AnyElement {
    ShelfView::new(shelf_of(&PLACED), no_actions()).into_any_element()
}

fn shelf_seven(_: &Theme) -> AnyElement {
    ShelfView::new(shelf_of(&SEVEN), no_actions()).into_any_element()
}

/// The draft's settings as it opens. Its sample values live only here.
fn draft_settings() -> SettingsState {
    SettingsState {
        port: PortLook::Auto {
            first: 24800,
            last: 24809,
        },
        wait_at_edge_ms: Some(250),
        double_tap_ms: Some(0),
        relative_movement: false,
        scroll_lock_keeps_cursor: true,
        share_clipboard: true,
        too_big_notice: true,
    }
}

fn settings(_: &Theme) -> AnyElement {
    SettingsView::new(draft_settings()).into_any_element()
}

/// The draft once the port is set by hand and the clipboard is no longer shared, which dims the notice about it.
fn settings_manual(_: &Theme) -> AnyElement {
    SettingsView::new(SettingsState {
        port: PortLook::Manual(24800),
        share_clipboard: false,
        ..draft_settings()
    })
    .into_any_element()
}

fn settings_empty(_: &Theme) -> AnyElement {
    SettingsView::new(SettingsState::default()).into_any_element()
}

/// The draft's sample log. Its lines live only here.
fn draft_log() -> LogState {
    let line = |time: &'static str, level, message: &'static str| LogLine {
        time: time.into(),
        level,
        message: message.into(),
    };
    LogState {
        lines: vec![
            line(
                "10:02:11",
                LogLevel::Warn,
                "port 24800 is in use by another program, trying 24801",
            ),
            line(
                "10:02:11",
                LogLevel::Info,
                "listening on [::]:24801 and 0.0.0.0:24801",
            ),
            line(
                "10:02:11",
                LogLevel::Info,
                "mdns: advertising this computer as studio-mac on port 24801",
            ),
            line(
                "10:02:12",
                LogLevel::Info,
                "mdns: found desk-pc at 192.168.0.21, trusted",
            ),
            line(
                "10:02:12",
                LogLevel::Info,
                "desk-pc: connected, tls 1.3, X25519MLKEM768",
            ),
            line(
                "10:02:12",
                LogLevel::Info,
                "desk-pc: handshake, layout rev 14 on both, studio-mac in control",
            ),
            line(
                "10:05:40",
                LogLevel::Warn,
                "\"thinkpad\" did not answer for 30 s, marked offline",
            ),
            line(
                "10:14:03",
                LogLevel::Info,
                "mdns: found air-13 at 192.168.0.40",
            ),
            line(
                "10:14:03",
                LogLevel::Info,
                "air-13 is not in the layout, on the shelf",
            ),
        ],
    }
}

fn log(_: &Theme) -> AnyElement {
    LogView::new(draft_log()).into_any_element()
}

fn log_empty(_: &Theme) -> AnyElement {
    LogView::new(LogState::default()).into_any_element()
}

/// The draft's round trips to desk-pc, in milliseconds (`PING` in `design/src/lib/desk.svelte.ts`); its graph repeats them
/// to fill its 40 places.
const PING: [f32; 12] = [2., 2., 3., 2., 4., 2., 3., 2., 2., 6., 3., 2.];

/// The draft's facts under the debug window's computers. Its sample values live only here.
fn draft_debug_facts() -> DebugFacts {
    DebugFacts {
        tls: Some("1.3 \u{b7} X25519MLKEM768".into()),
        port: Some("24801 auto".into()),
        mdns_service: Some("_burrow._tcp".into()),
        layout_rev: Some("14 \u{b7} same on all".into()),
        in_control: Some("studio-mac".into()),
        last_clipboard: Some("studio-mac \u{b7} 12 KB".into()),
        fingerprint: Some("3F:A1:0C:77:5D:92:E4:18".into()),
    }
}

/// The draft's debug window as it opens: desk-pc answering and thinkpad not. Its sample values live only here.
fn debug(_: &Theme) -> AnyElement {
    debug_window(DebugState {
        computers: vec![
            DebugComputer {
                name: "desk-pc".into(),
                link: ComputerLink::Live {
                    latency: "2 ms".into(),
                    samples: (0..40).map(|index| PING[index % PING.len()]).collect(),
                },
            },
            DebugComputer {
                name: "thinkpad".into(),
                link: ComputerLink::Offline,
            },
        ],
        facts: draft_debug_facts(),
    })
}

/// The debug window as it stands on the screen: the view in the edge saseon's root draws round it, at the window's
/// size.
fn debug_window(state: DebugState) -> AnyElement {
    let size = debug_window_size(&state);
    div()
        .w(size.width)
        .h(size.height)
        .child(
            debug_border(WindowBorder::new().maximized(false))
                .child(DebugView::new(state, no_debug_actions())),
        )
        .into_any_element()
}

/// desk-pc connected but not yet measured, which the draft has no picture of (its `lat === null`), and thinkpad not.
fn debug_measuring(_: &Theme) -> AnyElement {
    debug_window(DebugState {
        computers: vec![
            DebugComputer {
                name: "desk-pc".into(),
                link: ComputerLink::Measuring,
            },
            DebugComputer {
                name: "thinkpad".into(),
                link: ComputerLink::Offline,
            },
        ],
        facts: draft_debug_facts(),
    })
}

fn debug_empty(_: &Theme) -> AnyElement {
    debug_window(DebugState::default())
}

fn no_debug_actions() -> DebugActions {
    DebugActions {
        on_close: Box::new(|_, _, _| {}),
    }
}

/// The switch off, on and dimmed, and the option line in three of those looks, with the draft's titles.
fn switches(_: &Theme) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(20.))
        .child(
            div()
                .flex()
                .gap(px(16.))
                .child(Switch::new("Off").accessibility_label("Off"))
                .child(Switch::new("On").accessibility_label("On").checked(true))
                .child(
                    Switch::new("Off, dimmed")
                        .accessibility_label("Off, dimmed")
                        .disabled(true),
                )
                .child(
                    Switch::new("On, dimmed")
                        .accessibility_label("On, dimmed")
                        .checked(true)
                        .disabled(true),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(20.))
                .w(px(547.))
                .child(
                    Switch::new("Relative mouse movement")
                        .label("Relative mouse movement")
                        .icon(IconName::Cursor),
                )
                .child(
                    Switch::new("Scroll Lock keeps the cursor here")
                        .label("Scroll Lock keeps the cursor here")
                        .icon(IconName::Keycap)
                        .checked(true),
                )
                .child(
                    Switch::new("Tell me when it is too big to share")
                        .label("Tell me when it is too big to share")
                        .icon(IconName::Warn)
                        .checked(true)
                        .disabled(true),
                ),
        )
        .into_any_element()
}

fn notice_found(_: &Theme) -> AnyElement {
    notice("pi-zero", NoticeKind::FoundNearby)
}

/// What several computers do at once is one notice, which says how many they are.
fn notice_found_several(_: &Theme) -> AnyElement {
    notice_about("3 computers", true, NoticeKind::FoundNearby)
}

// The names are the draft's samples: its "connected" button joins thinkpad and its "disconnected" one drops desk-pc.
fn notice_connected(_: &Theme) -> AnyElement {
    notice("thinkpad", NoticeKind::Connected)
}

fn notice_disconnected(_: &Theme) -> AnyElement {
    notice("desk-pc", NoticeKind::Disconnected)
}

fn notice_clipboard(_: &Theme) -> AnyElement {
    notice("desk-pc", NoticeKind::ClipboardTooBig)
}

fn notice(name: &'static str, kind: NoticeKind) -> AnyElement {
    notice_about(name, false, kind)
}

fn notice_about(who: &'static str, several: bool, kind: NoticeKind) -> AnyElement {
    NoticeCardView::new(
        NoticeCardState {
            number: 1,
            who: who.into(),
            several,
            kind,
        },
        NoticeMotion::Arriving,
        NoticeCardActions {
            on_press: Box::new(|_, _, _| {}),
            on_hover: Box::new(|_, _, _| {}),
        },
    )
    .into_any_element()
}

fn hold_cursor(_: &Theme) -> AnyElement {
    HoldCursorView::new(0.).into_any_element()
}

fn hold_cursor_held(_: &Theme) -> AnyElement {
    HoldCursorView::new(0.5).into_any_element()
}

/// The answer the draft gives when the port goes back to Auto.
fn toast(_: &Theme) -> AnyElement {
    Notification::new()
        .icon(IconName::Port)
        .accessibility_label("Port is now automatic.")
        .part("Auto")
        .into_any_element()
}

/// A question as the window asks it. A dialog is made with the app at hand, which a story has only while it is drawn.
#[derive(IntoElement)]
struct Question(fn(AlertDialog) -> AlertDialog);

impl RenderOnce for Question {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        (self.0)(AlertDialog::new(cx).show_cancel(true))
    }
}

fn question(asks: fn(AlertDialog) -> AlertDialog) -> AnyElement {
    Question(asks).into_any_element()
}

/// The question the draft asks before it changes the port.
fn ask(_: &Theme) -> AnyElement {
    question(|dialog| {
        dialog
            .icon(IconName::Port)
            .title("Change the port?")
            .description("Connected computers drop for a moment and come back on the new port.")
            .ok_text("Change")
    })
}

/// The question the draft asks before it takes a computer off the board, in the danger look as the desk asks it.
fn ask_remove(_: &Theme) -> AnyElement {
    question(|dialog| {
        dialog
            .icon(IconName::Trash)
            .title("Remove desk-pc?")
            .description("It goes back to the shelf, where it can be placed again.")
            .ok_text("Remove")
            .ok_variant(ButtonVariant::Danger)
    })
}

fn logos(theme: &Theme) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(16.))
        .child(logo(20., theme))
        .child(logo(64., theme))
        .into_any_element()
}

/// The sample code of the pairing stories: what a computer placed here shows, and what its user types there.
fn sample_code() -> PairingCode {
    PairingCode::from_random(482_913_u32.to_be_bytes())
}

/// This computer in the middle, air-13 placed here and waiting for its code, and thinkpad, which placed this computer
/// on its own desk and so arranges the two.
fn board_pairing(_: &Theme) -> AnyElement {
    let mut thinkpad = sample_card(
        "thinkpad",
        "thinkpad",
        Os::Linux,
        (1, 1),
        CardLook::Connected,
        false,
        false,
    );
    thinkpad.arranged_on = Some("thinkpad".into());
    thinkpad.movable = false;
    BoardView::new(BoardState {
        cards: vec![
            sample_card(
                "studio",
                "studio-mac",
                Os::Mac,
                (2, 1),
                CardLook::ThisComputer,
                false,
                true,
            ),
            sample_card(
                "air",
                "air-13",
                Os::Mac,
                (3, 1),
                CardLook::Waiting(sample_code()),
                false,
                false,
            ),
            thinkpad,
        ],
        joins: vec![sample_join(
            (1, 1),
            Toward::Right,
            JoinLook::Live {
                latency_ms: Some(2),
            },
        )],
    })
    .into_any_element()
}

fn desk_hint_pairing(_: &Theme) -> AnyElement {
    PairingHintView::new(Some(PairingHintState::Code {
        name: "air-13".into(),
        code: sample_code(),
    }))
    .into_any_element()
}

/// A card that macpro-xiyo arranges, on butterbook's desk.
fn arranged_by_macpro(id: &str, cell: (u8, u8), look: CardLook) -> BoardCardState {
    let mut card = sample_card(id, "macpro-xiyo", Os::Mac, cell, look, false, false);
    card.arranged_on = Some("macpro-xiyo".into());
    card.movable = false;
    card
}

/// butterbook's desk of burrow#66: macpro-xiyo put butterbook at its right, but its old key still stands left of
/// butterbook, so its new key stands above that, and the two desks disagree until the old one comes off.
fn board_disagree(_: &Theme) -> AnyElement {
    let mut macpro = arranged_by_macpro("macpro", (1, 0), CardLook::Connected);
    macpro.disagrees =
        Some("Desks disagree: macpro-xiyo belongs where another macpro-xiyo stands".into());
    BoardView::new(BoardState {
        cards: vec![
            sample_card(
                "butterbook",
                "butterbook",
                Os::Mac,
                (2, 1),
                CardLook::ThisComputer,
                false,
                true,
            ),
            arranged_by_macpro("old-macpro", (1, 1), CardLook::Offline),
            macpro,
            sample_card(
                "air",
                "air",
                Os::Mac,
                (0, 0),
                CardLook::Offline,
                false,
                false,
            ),
        ],
        joins: vec![sample_join((1, 1), Toward::Right, JoinLook::Down)],
    })
    .into_any_element()
}

/// The line under butterbook's board in burrow#66.
fn desk_hint_disagree(_: &Theme) -> AnyElement {
    PairingHintView::new(Some(PairingHintState::Disagreeing {
        said: "Desks disagree: macpro-xiyo belongs where another macpro-xiyo stands. Move or remove the other \
               macpro-xiyo, or move the two on macpro-xiyo."
            .into(),
    }))
    .into_any_element()
}

/// The line under macpro-xiyo's board in burrow#66.
fn desk_hint_disagree_there(_: &Theme) -> AnyElement {
    PairingHintView::new(Some(PairingHintState::Disagreeing {
        said: "Desks disagree: on butterbook, another macpro-xiyo stands where this computer belongs. Move or \
               remove the other macpro-xiyo there, or move butterbook here."
            .into(),
    }))
    .into_any_element()
}

/// macpro-xiyo's old key, chosen on butterbook's desk: nothing answers for it, and Remove takes it off.
fn inspector_unheard(_: &Theme) -> AnyElement {
    InspectorView::new(InspectorState {
        name: "macpro-xiyo".into(),
        os: Os::Mac,
        address: None,
        encryption: None,
        note: Some("Arranged on macpro-xiyo".into()),
        lock_screen: None,
        removable: true,
        key: sample_key("e2a9 6b10 c4f7 3d58"),
        ssh: Some(SshOffer::NoHost),
    })
    .on_remove(|_, _, _| {})
    .into_any_element()
}

/// What Remove asks of a computer nothing answers for: it is not on the shelf to go back to. In the danger look.
fn ask_remove_unheard(_: &Theme) -> AnyElement {
    question(|dialog| {
        dialog
            .icon(IconName::Trash)
            .title("End pairing with macpro-xiyo?")
            .description("It is not heard nearby, so it leaves the desk and is trusted no more.")
            .ok_text("End pairing")
            .ok_variant(ButtonVariant::Danger)
    })
}

/// thinkpad placed this computer on its desk, so it arranges the two: its line says so and Remove ends the pairing.
fn inspector_arranged(_: &Theme) -> AnyElement {
    InspectorView::new(InspectorState {
        name: "thinkpad".into(),
        os: Os::Linux,
        address: Some("192.168.0.33".into()),
        encryption: Some("TLS 1.3 \u{b7} ML-KEM".into()),
        note: Some("Arranged on thinkpad".into()),
        lock_screen: None,
        removable: true,
        key: sample_key("7d04 e8b2 19af 6c35"),
        ssh: None,
    })
    .on_remove(|_, _, _| {})
    .into_any_element()
}

/// able-tei, placed here and waiting for its code, which nobody can type there: a Host of the SSH config has its name.
fn inspector_ssh(_: &Theme) -> AnyElement {
    InspectorView::new(InspectorState {
        name: "able-tei".into(),
        os: Os::Windows,
        address: Some("192.168.0.40".into()),
        encryption: None,
        note: None,
        lock_screen: None,
        removable: true,
        key: sample_key("9c3e 0a71 f25b 84d6"),
        ssh: Some(SshOffer::Ready {
            host: "able-tei".into(),
        }),
    })
    .on_pair_over_ssh(|_, _, _| {})
    .on_copy_key(|_, _, _| {})
    .on_paste_key(|_, _, _| {})
    .on_remove(|_, _, _| {})
    .into_any_element()
}

fn remote_desktop(
    heading: &'static str,
    help: &'static str,
    switch: Option<RemoteDesktopSwitch>,
) -> AnyElement {
    RemoteDesktopView {
        state: RemoteDesktopState {
            heading: heading.into(),
            help: help.into(),
            switch,
        },
        press: |_: &saseon::ClickEvent, _: &mut Window, _: &mut App| {},
    }
    .into_any_element()
}

fn remote_desktop_off(_: &Theme) -> AnyElement {
    remote_desktop(
        "Remote Desktop is off",
        "able-tei takes no Remote Desktop connections.",
        Some(RemoteDesktopSwitch::TurnOn),
    )
}

fn remote_desktop_turning_on(_: &Theme) -> AnyElement {
    remote_desktop(
        "Remote Desktop is off",
        "able-tei is turning it on.",
        Some(RemoteDesktopSwitch::TurningOn),
    )
}

fn remote_desktop_on(_: &Theme) -> AnyElement {
    remote_desktop(
        "Remote Desktop is on",
        "able-tei takes Remote Desktop connections. Sign in with an account of able-tei that has a password.",
        Some(RemoteDesktopSwitch::Open),
    )
}

fn remote_desktop_held_off(_: &Theme) -> AnyElement {
    remote_desktop(
        "Remote Desktop is off",
        "An administrator\u{2019}s policy on able-tei holds it off, so Burrow can\u{2019}t turn it on.",
        None,
    )
}

fn remote_desktop_home(_: &Theme) -> AnyElement {
    remote_desktop(
        "No Remote Desktop",
        "able-tei has Windows Home, which takes no Remote Desktop connections.",
        None,
    )
}

fn remote_desktop_unreadable(_: &Theme) -> AnyElement {
    remote_desktop(
        "Remote Desktop",
        "Burrow on able-tei could not read whether it is on.",
        None,
    )
}

/// What stands there whichever card is chosen: one computer to open and one to turn on.
fn remote_desktop_offers(_: &Theme) -> AnyElement {
    let offer = |id: &str, name: &'static str, switch| RemoteDesktopOffer {
        computer: ComputerId::from_claim(id).expect("a sample id is letters"),
        name: name.into(),
        switch,
    };
    RemoteDesktopOffersView {
        offers: vec![
            offer("tei", "able-tei", RemoteDesktopSwitch::Open),
            offer("desk", "desk-pc", RemoteDesktopSwitch::TurnOn),
        ],
        press: Box::new(|_, _, _| {}),
    }
    .into_any_element()
}

fn remote_desktop_not_connected(_: &Theme) -> AnyElement {
    remote_desktop(
        "Remote Desktop",
        "Whether it is on shows once able-tei is connected.",
        None,
    )
}

/// A picture of four tiles, each a quarter of the screen in a colour of its own: orange, green, blue and white.
#[derive(IntoElement)]
struct OtherScreen;

impl RenderOnce for OtherScreen {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let picture = window.use_keyed_state("story-screen", cx, |window, cx| {
            let quarters = [
                (0, 0, [0x00, 0x80, 0xff, 0xff]),
                (320, 0, [0x40, 0xa0, 0x20, 0xff]),
                (0, 180, [0xe0, 0x60, 0x20, 0xff]),
                (320, 180, [0xff; 4]),
            ];
            let tiles = quarters.map(|(left, top, bgra)| {
                Tile::new(left, top, 320, 180, &bgra.repeat(320 * 180))
                    .expect("as many pixels as it says")
            });
            let mut state = LivePictureState::new(window, cx);
            state.show(Picture::new(640, 360, tiles.to_vec()), cx);
            state
        });
        div()
            .w_full()
            .h(px(400.))
            .child(LivePicture::new("story-picture", &picture).size_full())
    }
}

fn remote_screen(_: &Theme) -> AnyElement {
    OtherScreen.into_any_element()
}

fn remote_strip_as(
    way: &'static str,
    is_reachable: bool,
    is_shown: bool,
    sent: bool,
) -> AnyElement {
    StripView {
        state: StripState {
            name: "able-tei".into(),
            os: Os::Windows,
            way: way.into(),
            is_reachable,
            is_shown,
        },
        fit: !sent,
        sent,
        focus: None,
        actions: StripActions {
            close: Box::new(|_, _, _| {}),
            set_fit: Box::new(|_, _, _| {}),
            send_ctrl_alt_del: Box::new(|_, _, _| {}),
        },
    }
    .into_any_element()
}

fn remote_strip(_: &Theme) -> AnyElement {
    remote_strip_as("Nearby · 3 ms", true, true, false)
}

fn remote_strip_sent(_: &Theme) -> AnyElement {
    remote_strip_as("Nearby · 3 ms", true, true, true)
}

fn remote_strip_away(_: &Theme) -> AnyElement {
    remote_strip_as("Not reachable", false, false, false)
}

/// Who signs in, with the two fields a window keeps for it.
#[derive(IntoElement)]
struct SignIn {
    trouble: Option<&'static str>,
    is_signing_in: bool,
}

impl RenderOnce for SignIn {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let user = window.use_keyed_state("story-user", cx, |window, cx| {
            InputState::new(window, cx).placeholder("name or e-mail address")
        });
        let password = window.use_keyed_state("story-password", cx, |window, cx| {
            InputState::new(window, cx).masked(true)
        });
        div().w_full().h(px(420.)).child(SignInView {
            state: SignInState {
                heading: "Sign in to able-tei".into(),
                note: "With an account of able-tei that has a password. The password goes to able-tei alone and is not \
                       kept."
                    .into(),
                trouble: self.trouble.map(Into::into),
                is_signing_in: self.is_signing_in,
            },
            user,
            password,
            actions: SignInActions {
                on_sign_in: Box::new(|_, _, _| {}),
            },
        })
    }
}

fn remote_sign_in(_: &Theme) -> AnyElement {
    SignIn {
        trouble: None,
        is_signing_in: false,
    }
    .into_any_element()
}

fn remote_sign_in_refused(_: &Theme) -> AnyElement {
    SignIn {
        trouble: Some("The user name or the password is wrong."),
        is_signing_in: false,
    }
    .into_any_element()
}

fn remote_signing_in(_: &Theme) -> AnyElement {
    SignIn {
        trouble: None,
        is_signing_in: true,
    }
    .into_any_element()
}

fn remote_told(_: &Theme) -> AnyElement {
    div()
        .flex()
        .child(told("able-tei", ["Control", "Shift", "Option", "Command"]))
        .into_any_element()
}

/// What Turn on Remote Desktop asks first: who can then try to sign in, and with what.
fn ask_turn_on_remote_desktop(_: &Theme) -> AnyElement {
    question(|dialog| {
        dialog
        .icon(IconName::Power)
        .title("Turn on Remote Desktop to able-tei?")
        .description(
            "Any device on its network can then try to sign in to able-tei, with an account of able-tei that has a \
             password. Turn it off again in Windows Settings there.",
        )
        .ok_text("Turn on")
    })
}

fn toast_remote_desktop_not_on(_: &Theme) -> AnyElement {
    answer(ToastNews::Said {
        icon: IconName::Warn,
        say: "Remote Desktop to able-tei is still not on. Turn it on in Windows Settings there."
            .into(),
        parts: vec!["able-tei".into(), "Remote Desktop not on".into()],
    })
    .into_any_element()
}

/// A key as the inspector shows it: `first` and three more lines of the same sample.
fn sample_key(first: &'static str) -> [SharedString; 4] {
    [
        first.into(),
        "a5d1 7e3c 08f9 b264".into(),
        "3b7a c90e 51d8 f612".into(),
        "e04f 8a2d 6c95 17b3".into(),
    ]
}

/// What Pair over SSH asks first.
fn ask_pair_over_ssh(_: &Theme) -> AnyElement {
    question(|dialog| {
        dialog
        .icon(IconName::Link)
        .title("Pair with able-tei over SSH?")
        .description("Burrow runs ssh able-tei with your SSH config and keys, and the two Burrows swap keys. SSH asks \
             nothing here, so sign in to able-tei once in a terminal first.")
        .ok_text("Pair")
    })
}

/// What a pasted key asks before it is trusted: the key whole, to compare with what that computer shows.
fn ask_trust_key(_: &Theme) -> AnyElement {
    question(|dialog| {
        dialog
        .icon(IconName::Lock)
        .title("Trust able-tei?")
        .description("Key 9c3e 0a71 f25b 84d6 a5d1 7e3c 08f9 b264 3b7a c90e 51d8 f612 e04f 8a2d 6c95 17b3. Trust it only \
             if able-tei shows the same key.")
        .ok_text("Trust")
    })
}

fn toast_paired_over_ssh(_: &Theme) -> AnyElement {
    answer(ToastNews::Said {
        icon: IconName::Link,
        say: "able-tei and this computer trust each other, through SSH to able-tei.".into(),
        parts: vec!["able-tei".into(), "paired over SSH".into()],
    })
    .into_any_element()
}

fn toast_ssh_failed(_: &Theme) -> AnyElement {
    answer(ToastNews::Said {
        icon: IconName::Warn,
        say: "SSH could not sign in to able-tei without asking: Host key verification failed. Run ssh able-tei \
              once in a terminal. Nothing was trusted."
            .into(),
        parts: vec!["able-tei".into(), "SSH sign-in failed".into()],
    })
    .into_any_element()
}

fn notice_pairing_asked(_: &Theme) -> AnyElement {
    notice("thinkpad", NoticeKind::PairingAsked)
}

fn notice_pairing_ended(_: &Theme) -> AnyElement {
    notice("thinkpad", NoticeKind::PairingEnded)
}

fn toast_declined(_: &Theme) -> AnyElement {
    answer(ToastNews::Declined {
        name: "air-13".into(),
    })
    .into_any_element()
}

fn toast_arranged(_: &Theme) -> AnyElement {
    answer(ToastNews::Arranged {
        on: "thinkpad".into(),
    })
    .into_any_element()
}

/// The dialog of thinkpad's ask, with `typed` in the code and `wrong` under it.
fn pairing_dialog(typed: &'static str, wrong: Option<&'static str>) -> PairingSample {
    asked_by("thinkpad", typed, wrong, None)
}

/// The dialog of `name`'s ask; `replace` says whether a computer of that name stands on the desk already, and whether
/// the user said the one that asks replaces it.
fn asked_by(
    name: &'static str,
    typed: &'static str,
    wrong: Option<&'static str>,
    replace: Option<bool>,
) -> PairingSample {
    PairingSample {
        state: PairingDialogState {
            name: name.into(),
            wrong: wrong.map(Into::into),
            replace,
        },
        typed,
    }
}

/// The dialog with a field of its own, which holds what is typed, as the field writes it.
#[derive(IntoElement)]
struct PairingSample {
    state: PairingDialogState,
    typed: &'static str,
}

impl RenderOnce for PairingSample {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let typed = self.typed;
        let code = window.use_keyed_state("story-code", cx, |window, cx| {
            code_field(window, cx).default_value(typed)
        });
        PairingDialogView::new(
            self.state,
            &code,
            PairingDialogActions {
                on_replace: Box::new(|_, _, _| {}),
                on_decline: Box::new(|_, _, _| {}),
            },
        )
    }
}

/// macpro-xiyo asks butterbook with its new key, and its old key stands on butterbook's desk: burrow#66.
fn pairing_namesake(_: &Theme) -> AnyElement {
    asked_by("macpro-xiyo", "", None, Some(false)).into_any_element()
}

fn pairing_namesake_replacing(_: &Theme) -> AnyElement {
    asked_by("macpro-xiyo", "482 9", None, Some(true)).into_any_element()
}

fn pairing(_: &Theme) -> AnyElement {
    pairing_dialog("", None).into_any_element()
}

fn pairing_typed(_: &Theme) -> AnyElement {
    pairing_dialog("482 9", None).into_any_element()
}

fn pairing_wrong(_: &Theme) -> AnyElement {
    pairing_dialog("", Some("Wrong code. 2 tries left.")).into_any_element()
}

fn window_pairing(_: &Theme) -> AnyElement {
    desk_window(
        WindowView::new(window_actions(), sharing_toolbar(), div())
            .dialog(pairing_dialog("", None)),
    )
}

fn window_toast(_: &Theme) -> AnyElement {
    desk_window(
        WindowView::new(window_actions(), sharing_toolbar(), div()).toast(answer(
            ToastNews::Declined {
                name: "air-13".into(),
            },
        )),
    )
}

fn no_desk(_: &Theme) -> AnyElement {
    NoDeskView::new(
        "Burrow's service is not running on this computer. To install and start it, run burrow service install in a \
         terminal opened as administrator."
            .into(),
        Box::new(|_, _, _| {}),
    )
    .into_any_element()
}

/// The stories show the shelf and press nothing.
fn no_actions() -> ShelfActions {
    ShelfActions {
        on_drag: Box::new(|_, _, _| {}),
        on_ignore: Box::new(|_, _, _| {}),
        on_restore: Box::new(|_, _, _| {}),
        on_place: Box::new(|_, _, _| {}),
        on_undo: Box::new(|_, _, _| {}),
    }
}

fn shelf_of(samples: &[Sample]) -> ShelfState {
    ShelfState {
        cards: samples
            .iter()
            .map(|&(id, name, os, look)| card(id, name, os, look))
            .collect(),
    }
}

fn card(id: &str, name: &str, os: Os, look: ShelfCardLook) -> ShelfCardState {
    ShelfCardState {
        id: ComputerId::from_claim(id).expect("the sample ids are short ASCII words and dashes"),
        name: name.to_owned().into(),
        os,
        look,
    }
}

#[cfg(all(test, target_os = "macos"))]
mod pictures;

#[cfg(test)]
mod story_snapshots;

#[cfg(test)]
mod tests {
    use saseon::{TestAppContext, VisualTestContext};

    use super::*;

    // Written out because `debug_bounds` takes a `&'static str`.
    const CARD_SELECTORS: [&str; 13] = [
        "shelf-card-air",
        "shelf-card-surface",
        "shelf-card-kiosk",
        "shelf-card-placed-air",
        "shelf-card-placed-surface",
        "shelf-card-placed-kiosk",
        "shelf-card-seven-studio",
        "shelf-card-seven-air",
        "shelf-card-seven-desk",
        "shelf-card-seven-thinkpad",
        "shelf-card-seven-pi",
        "shelf-card-seven-loft",
        "shelf-card-seven-den",
    ];

    fn the_library_window(cx: &mut TestAppContext) -> VisualTestContext {
        cx.update(open_library);
        cx.run_until_parked();
        let windows = cx.windows();
        assert_eq!(windows.len(), 1, "one window is open");
        let handle = windows[0]
            .downcast::<Library>()
            .expect("the window shows the Library");
        VisualTestContext::from_window(handle.into(), cx)
    }

    #[saseon::test]
    fn the_library_shows_every_story(cx: &mut TestAppContext) {
        let mut window = the_library_window(cx);
        for key in STORIES.iter().map(|story| story.key) {
            assert!(window.debug_bounds(key).is_some(), "{key} is drawn");
        }
    }

    #[saseon::test]
    fn every_sample_card_is_drawn(cx: &mut TestAppContext) {
        let mut window = the_library_window(cx);
        for selector in CARD_SELECTORS {
            assert!(
                window.debug_bounds(selector).is_some(),
                "{selector} is drawn"
            );
        }
    }

    #[test]
    fn the_samples_and_the_selectors_name_the_same_cards() {
        let from_samples: Vec<String> = THREE
            .iter()
            .chain(&PLACED)
            .chain(&SEVEN)
            .map(|(id, ..)| format!("shelf-card-{id}"))
            .collect();
        assert_eq!(from_samples, CARD_SELECTORS);
    }
}
