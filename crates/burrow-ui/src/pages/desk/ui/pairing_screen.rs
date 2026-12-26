use burrow_app::{Msg, Snapshot};
use burrow_domain::{ComputerId, PairingCode};
use saseon::dialog::DialogId;
use saseon::input::{InputEvent, InputState};
use saseon::{
    AppContext as _, Context, Entity, Focusable as _, IntoElement, ParentElement as _, Render,
    SharedString, Subscription, Window, WindowExt as _, div,
};

use super::pairing_view::{PairingState, PairingView, code_field, pairing_dialog_of};
use crate::pages::desk::api;

/// A computer that asks to pair, as the dialog shows it.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct PairingAskState {
    pub(crate) computer: ComputerId,
    pub(crate) name: SharedString,
    /// Another computer of the same name and system on the desk, which the one that asks may be with a new key.
    pub(crate) namesake: Option<Namesake>,
    /// What is said of the wrong codes typed for it so far; none before the first.
    pub(crate) wrong: Option<SharedString>,
}

/// A computer on the desk named as the one that asks to pair.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Namesake {
    pub(crate) computer: ComputerId,
    pub(crate) name: SharedString,
}

/// The pairing dialog over the window. It draws the last snapshot's ask and holds no rule: whether a code is right, and
/// how many tries are left, is the core's. The digits being typed are its own until the sixth, which sends the code; they
/// are never logged. It stands over whichever page is open, in saseon's dialog, which keeps the focus inside.
pub(crate) struct PairingScreen {
    ask: Option<PairingAskState>,
    /// Whose ask the dialog over the window is about, and the dialog while it is open: declined, it closes itself, and
    /// whose it was is kept until the ask goes, so one the core has not yet declined is not put again.
    put: Option<(ComputerId, Option<DialogId>)>,
    /// The field the code is typed in, which keeps the digits, the selection and what Undo goes back to.
    code: Entity<InputState>,
    _code_changes: Subscription,
    /// Whether the user said the computer that asks replaces its namesake on the desk. Never so before the user says
    /// it: a name proves nothing.
    replacing: bool,
    to_core: Box<dyn Fn(Msg)>,
}

impl PairingScreen {
    pub(crate) fn new(
        to_core: impl Fn(Msg) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let code = cx.new(|cx| code_field(window, cx));
        let code_changes = cx.subscribe_in(&code, window, |pairing, _, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                pairing.send_when_whole(window, cx);
            }
        });
        Self {
            ask: None,
            put: None,
            code,
            _code_changes: code_changes,
            replacing: false,
            to_core: Box::new(to_core),
        }
    }

    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        let latest = api::pairing_ask_state(snapshot);
        let namesake = |ask: &Option<PairingAskState>| {
            ask.as_ref().and_then(|ask| {
                ask.namesake
                    .as_ref()
                    .map(|namesake| namesake.computer.clone())
            })
        };
        if namesake(&self.ask) != namesake(&latest) {
            self.replacing = false;
        }
        self.ask = latest;
        cx.notify();
    }

    /// Puts the dialog of the computer that asks now over the window, in place of the one before it, or takes that one
    /// away when none asks. Another ask starts with an empty code. The window's root calls it once each frame is drawn.
    pub(crate) fn put_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asker = self.ask.as_ref().map(|ask| &ask.computer);
        if asker == self.put.as_ref().map(|(put, _)| put) {
            return;
        }
        let asker = asker.cloned();
        if let Some((_, Some(open))) = self.put.take() {
            window.close_dialog_by_id(open, cx);
        }
        self.put = asker.map(|computer| {
            self.empty_code(window, cx);
            (computer, Some(self.open_dialog(window, cx)))
        });
    }

    fn open_dialog(&self, window: &mut Window, cx: &mut Context<Self>) -> DialogId {
        let pairing = cx.entity();
        let code = self.code.focus_handle(cx);
        window.open_dialog(cx, move |dialog, _, cx| {
            let Some(name) = pairing.read(cx).ask.as_ref().map(|ask| ask.name.clone()) else {
                return dialog;
            };
            let declined = pairing.clone();
            pairing_dialog_of(dialog, &name, pairing.clone(), move |_, cx| {
                declined.update(cx, |pairing, _| pairing.decline());
            })
            .focus_on_open(&code)
        })
    }

    /// Escape and the Decline button: the user will not pair with the computer that asks.
    fn decline(&mut self) {
        if let Some((_, open)) = &mut self.put {
            *open = None;
        }
        if let Some(ask) = &self.ask {
            (self.to_core)(Msg::DeclinePairing(ask.computer.clone()));
        }
    }

    /// The offer's check box: the user says the computer that asks is the one of the same name, or takes it back.
    /// Pressed with the pointer it hands the focus back to the code, so the digits typed next go there; from the
    /// keyboard the focus stays, as a check box's does.
    fn set_replacing(&mut self, checked: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.replacing = checked;
        if !window.last_input_was_keyboard() {
            self.code.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    /// The sixth digit sends the code, typed or pasted, and the field is empty for another try.
    fn send_when_whole(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ask) = &self.ask else { return };
        let Some(code) = PairingCode::from_typed(&self.code.read(cx).unmask_value()) else {
            return;
        };
        (self.to_core)(Msg::EnterPairingCode {
            computer: ask.computer.clone(),
            code,
            replacing: ask
                .namesake
                .as_ref()
                .filter(|_| self.replacing)
                .map(|namesake| namesake.computer.clone()),
        });
        self.empty_code(window, cx);
    }

    fn empty_code(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.code
            .update(cx, |code, cx| code.set_value("", window, cx));
    }
}

/// What stands in the dialog.
impl Render for PairingScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().children(self.ask.clone().map(|ask| PairingView {
            state: PairingState {
                name: ask.name,
                wrong: ask.wrong,
                replace: ask.namesake.map(|_| self.replacing),
            },
            code: self.code.clone(),
            on_replace: Box::new(cx.listener(|pairing, checked: &bool, window, cx| {
                pairing.set_replacing(*checked, window, cx);
            })),
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, Receiver};

    use burrow_app::{PairingAsk, State};
    use burrow_testkit::build::{computer, fingerprint, id, pairing_code};
    use saseon::test::open;
    use saseon::theme::{Scheme, Theme, ThemeMode};
    use saseon::{Entity, Modifiers, TestAppContext, VisualTestContext};

    use super::*;

    fn asked_by(key: &str, name: &str) -> Snapshot {
        let mut snapshot = State::new(computer("studio", "studio-mac"), fingerprint(1)).snapshot();
        snapshot.pairing = Some(PairingAsk {
            computer: computer(key, name),
            wrong: 0,
            namesake: None,
        });
        snapshot
    }

    /// air-13's ask, with an air-13 of another key on the desk.
    fn asked_with_namesake() -> Snapshot {
        let mut snapshot = asked_by("air", "air-13");
        if let Some(ask) = &mut snapshot.pairing {
            ask.namesake = Some(computer("old-air", "air-13"));
        }
        snapshot
    }

    /// A window as the desk's: it puts the dialog over itself once each frame is drawn.
    struct Desk(Entity<PairingScreen>);

    impl Render for Desk {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let pairing = self.0.clone();
            window.defer(cx, move |window, cx| {
                pairing.update(cx, |pairing, cx| pairing.put_dialog(window, cx));
            });
            div()
        }
    }

    /// The dialog of air-13's ask; the messages it sends arrive in the receiver.
    fn asked(cx: &mut TestAppContext) -> (Entity<PairingScreen>, VisualTestContext, Receiver<Msg>) {
        asked_with(cx, &asked_by("air", "air-13"))
    }

    fn asked_with(
        cx: &mut TestAppContext,
        snapshot: &Snapshot,
    ) -> (Entity<PairingScreen>, VisualTestContext, Receiver<Msg>) {
        let (sent, messages) = mpsc::channel();
        cx.update(|cx| {
            cx.set_global(Theme::new(&Scheme::SASEON, ThemeMode::Light));
            saseon::app::install(cx, saseon::app::Commands::new("Burrow"));
        });
        let (desk, window) = open(cx, |window, cx| {
            let screen = cx.new(|cx| {
                let mut screen = PairingScreen::new(
                    move |msg| sent.send(msg).expect("the test is listening"),
                    window,
                    cx,
                );
                screen.show(snapshot, cx);
                screen
            });
            Desk(screen)
        });
        window.run_until_parked();
        let screen = desk.read_with(&window, |desk, _| desk.0.clone());
        (screen, window, messages)
    }

    /// The core presents another snapshot.
    fn show(screen: &Entity<PairingScreen>, window: &mut VisualTestContext, snapshot: &Snapshot) {
        screen.update(window, |screen, cx| screen.show(snapshot, cx));
        window.update(|window, _| window.refresh());
        window.run_until_parked();
    }

    fn typed(screen: &Entity<PairingScreen>, window: &mut VisualTestContext) -> String {
        screen.read_with(window, |screen, cx| {
            screen.code.read(cx).unmask_value().to_string()
        })
    }

    #[saseon::test]
    fn the_code_has_the_focus_when_the_dialog_comes(cx: &mut TestAppContext) {
        let (screen, mut window, _) = asked(cx);

        let focused =
            window.update(|window, cx| screen.read(cx).code.focus_handle(cx).is_focused(window));

        assert!(focused);
    }

    #[saseon::test]
    fn the_sixth_digit_sends_the_code_and_empties_the_field(cx: &mut TestAppContext) {
        let (screen, mut window, messages) = asked(cx);

        window.simulate_keystrokes("4 8 2 9 1");
        assert!(messages.try_iter().next().is_none());
        assert_eq!(typed(&screen, &mut window), "48291");
        window.simulate_keystrokes("3");

        assert_eq!(
            messages.try_iter().collect::<Vec<_>>(),
            [Msg::EnterPairingCode {
                computer: id("air"),
                code: pairing_code(482_913),
                replacing: None,
            }]
        );
        assert_eq!(typed(&screen, &mut window), "");
    }

    #[saseon::test]
    fn backspace_takes_a_digit_back_and_other_keys_type_nothing(cx: &mut TestAppContext) {
        let (screen, mut window, messages) = asked(cx);

        window.simulate_keystrokes("1 2 backspace a space");
        window.simulate_input("$");
        window.simulate_keystrokes("3");

        assert_eq!(typed(&screen, &mut window), "13");
        assert!(messages.try_iter().next().is_none());
    }

    /// The keys of the Edit menu, whose items send the same.
    #[saseon::test]
    fn the_code_is_edited_as_any_text(cx: &mut TestAppContext) {
        let (screen, mut window, messages) = asked(cx);
        let main = if cfg!(target_os = "macos") {
            "cmd"
        } else {
            "ctrl"
        };
        let press = |window: &mut VisualTestContext, key: &str| {
            window.simulate_keystrokes(&format!("{main}-{key}"));
        };

        window.simulate_keystrokes("4 8 2");
        press(&mut window, "a");
        press(&mut window, "x");
        assert_eq!(typed(&screen, &mut window), "");
        press(&mut window, "z");
        assert_eq!(typed(&screen, &mut window), "482", "undone");
        press(&mut window, "c");
        assert!(messages.try_iter().next().is_none());
    }

    #[saseon::test]
    fn a_pasted_code_is_sent_however_it_is_written(cx: &mut TestAppContext) {
        let (screen, mut window, messages) = asked(cx);
        let paste = if cfg!(target_os = "macos") {
            "cmd-v"
        } else {
            "ctrl-v"
        };

        for copied in ["482913", "482 913"] {
            window.write_to_clipboard(saseon::ClipboardItem::new_string(copied.to_owned()));
            window.simulate_keystrokes(paste);

            assert_eq!(
                messages.try_iter().collect::<Vec<_>>(),
                [Msg::EnterPairingCode {
                    computer: id("air"),
                    code: pairing_code(482_913),
                    replacing: None,
                }],
                "{copied:?}"
            );
            assert_eq!(typed(&screen, &mut window), "");
        }
    }

    #[saseon::test]
    fn decline_says_no_to_the_computer_that_asks(cx: &mut TestAppContext) {
        let (_, mut window, messages) = asked(cx);
        let decline = window
            .debug_bounds("pairing-decline")
            .expect("the dialog has Decline");

        window.simulate_click(decline.center(), Modifiers::none());

        assert_eq!(
            messages.try_iter().collect::<Vec<_>>(),
            [Msg::DeclinePairing(id("air"))]
        );
    }

    #[saseon::test]
    fn the_focus_stays_in_the_dialog(cx: &mut TestAppContext) {
        let (screen, mut window, messages) = asked(cx);

        window.simulate_keystrokes("tab 1");
        assert_eq!(typed(&screen, &mut window), "", "Decline has the focus");
        window.simulate_keystrokes("tab 1");

        assert_eq!(typed(&screen, &mut window), "1", "and then the code again");
        assert!(messages.try_iter().next().is_none());
    }

    #[saseon::test]
    fn escape_declines_and_the_dialog_does_not_come_back_before_the_core_has_answered(
        cx: &mut TestAppContext,
    ) {
        let (screen, mut window, messages) = asked(cx);

        window.simulate_keystrokes("escape");

        assert_eq!(
            messages.try_iter().collect::<Vec<_>>(),
            [Msg::DeclinePairing(id("air"))]
        );
        show(&screen, &mut window, &asked_by("air", "air-13"));
        assert!(window.debug_bounds("pairing").is_none(), "it was answered");
        let nobody = State::new(computer("studio", "studio-mac"), fingerprint(1)).snapshot();
        show(&screen, &mut window, &nobody);
        show(&screen, &mut window, &asked_by("air", "air-13"));
        assert!(window.debug_bounds("pairing").is_some(), "it asks anew");
    }

    #[saseon::test]
    fn no_namesake_offers_nothing_to_replace(cx: &mut TestAppContext) {
        let (_, mut window, _) = asked(cx);

        assert!(window.debug_bounds("pairing-replace").is_none());
        assert!(window.debug_bounds("pairing-namesake").is_none());
    }

    #[saseon::test]
    fn the_code_replaces_the_namesake_only_once_the_user_says_so(cx: &mut TestAppContext) {
        let (_, mut window, messages) = asked_with(cx, &asked_with_namesake());
        window.simulate_keystrokes("4 8 2 9 1 3");
        let replace = window
            .debug_bounds("pairing-replace")
            .expect("the dialog offers to replace the old air-13");

        window.simulate_click(replace.center(), Modifiers::none());
        window.simulate_keystrokes("4 8 2 9 1 3");

        assert_eq!(
            messages.try_iter().collect::<Vec<_>>(),
            [
                Msg::EnterPairingCode {
                    computer: id("air"),
                    code: pairing_code(482_913),
                    replacing: None,
                },
                Msg::EnterPairingCode {
                    computer: id("air"),
                    code: pairing_code(482_913),
                    replacing: Some(id("old-air")),
                },
            ]
        );
    }

    #[saseon::test]
    fn pressed_twice_the_offer_replaces_nothing(cx: &mut TestAppContext) {
        let (_, mut window, messages) = asked_with(cx, &asked_with_namesake());
        let replace = window
            .debug_bounds("pairing-replace")
            .expect("the dialog offers to replace the old air-13");

        window.simulate_click(replace.center(), Modifiers::none());
        window.simulate_click(replace.center(), Modifiers::none());
        window.simulate_keystrokes("4 8 2 9 1 3");

        assert_eq!(
            messages.try_iter().collect::<Vec<_>>(),
            [Msg::EnterPairingCode {
                computer: id("air"),
                code: pairing_code(482_913),
                replacing: None,
            }]
        );
    }

    #[saseon::test]
    fn another_namesake_takes_back_replacing(cx: &mut TestAppContext) {
        let (screen, mut window, _) = asked_with(cx, &asked_with_namesake());
        screen.update(&mut window, |screen, _| screen.replacing = true);

        show(&screen, &mut window, &asked_by("air", "air-13"));

        assert!(!screen.read_with(&window, |screen, _| screen.replacing));
    }

    #[saseon::test]
    fn another_ask_starts_with_an_empty_code(cx: &mut TestAppContext) {
        let (screen, mut window, _) = asked(cx);
        window.simulate_keystrokes("1 2");

        show(&screen, &mut window, &asked_by("mini", "mac-mini"));

        assert_eq!(typed(&screen, &mut window), "");
    }

    #[saseon::test]
    fn the_same_ask_again_keeps_what_was_typed(cx: &mut TestAppContext) {
        let (screen, mut window, _) = asked(cx);
        window.simulate_keystrokes("1 2");

        show(&screen, &mut window, &asked_by("air", "air-13"));

        assert_eq!(typed(&screen, &mut window), "12");
    }
}
