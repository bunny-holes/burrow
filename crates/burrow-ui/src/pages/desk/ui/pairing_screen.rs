use burrow_app::{Msg, Snapshot};
use burrow_domain::{ComputerId, PairingCode};
use saseon::input::{InputEvent, InputState};
use saseon::{
    AppContext as _, ClickEvent, Context, Entity, FocusHandle, Focusable as _, IntoElement, Render,
    SharedString, Subscription, Window, div,
};

use super::pairing_dialog_view::{
    PairingDialogActions, PairingDialogState, PairingDialogView, code_field,
};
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
/// are never logged. It stands over whichever page is open, so the window places it.
pub(crate) struct PairingScreen {
    ask: Option<PairingAskState>,
    /// The field the code is typed in, which keeps the digits, the selection and what Undo goes back to.
    code: Entity<InputState>,
    _code_changes: Subscription,
    /// Whether the user said the computer that asks replaces its namesake on the desk. Never so before the user says
    /// it: a name proves nothing.
    replacing: bool,
    /// Holds the dialog's controls, so Tab can tell when the focus would leave them.
    dialog_focus: FocusHandle,
    decline_focus: FocusHandle,
    /// Set when an ask comes, so the frame that first draws it empties the code and puts the focus in it.
    begins: bool,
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
            code,
            _code_changes: code_changes,
            replacing: false,
            dialog_focus: cx.focus_handle(),
            decline_focus: cx.focus_handle(),
            begins: false,
            to_core: Box::new(to_core),
        }
    }

    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        let latest = api::pairing_ask_state(snapshot);
        let asker = |ask: &Option<PairingAskState>| ask.as_ref().map(|ask| ask.computer.clone());
        if asker(&self.ask) != asker(&latest) {
            self.begins = latest.is_some();
        }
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

    /// Whether the dialog stands over the window.
    pub(crate) fn is_open(&self) -> bool {
        self.ask.is_some()
    }

    /// Escape and the Decline button: the user will not pair with the computer that asks.
    pub(crate) fn decline(&mut self, cx: &mut Context<Self>) {
        let Some(ask) = &self.ask else { return };
        (self.to_core)(Msg::DeclinePairing(ask.computer.clone()));
        cx.notify();
    }

    /// Tab and Shift-Tab while the dialog is open: the dialog keeps the focus, going round the code, the offer to
    /// replace when there is one, and Decline. The focus goes to the next stop in the window, and where that is outside
    /// the dialog, it goes round to the first stop, or the last going back.
    pub(crate) fn move_focus(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if forward {
            window.focus_next(cx);
        } else {
            window.focus_prev(cx);
        }
        if !self.dialog_focus.contains_focused(window, cx) {
            let round = if forward {
                self.code.focus_handle(cx)
            } else {
                self.decline_focus.clone()
            };
            round.focus(window, cx);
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

    fn actions(cx: &mut Context<Self>) -> PairingDialogActions {
        PairingDialogActions {
            on_replace: Box::new(cx.listener(|pairing, checked: &bool, window, cx| {
                pairing.set_replacing(*checked, window, cx);
            })),
            on_decline: Box::new(cx.listener(|pairing, _: &ClickEvent, _, cx| pairing.decline(cx))),
        }
    }
}

impl Render for PairingScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(ask) = self.ask.clone() else {
            return div().into_any_element();
        };
        if std::mem::take(&mut self.begins) {
            self.empty_code(window, cx);
            // The focus moves once this frame is drawn, since the code takes it only once it is in the frame.
            let code = self.code.focus_handle(cx);
            window.defer(cx, move |window, cx| code.focus(window, cx));
        }
        PairingDialogView::new(
            PairingDialogState {
                name: ask.name,
                wrong: ask.wrong,
                replace: ask.namesake.map(|_| self.replacing),
            },
            &self.code,
            Self::actions(cx),
        )
        .focus(&self.dialog_focus, &self.decline_focus)
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, Receiver};

    use burrow_app::{PairingAsk, State};
    use burrow_testkit::build::{computer, fingerprint, id, pairing_code};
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

    /// The dialog of air-13's ask, drawn alone; the messages it sends arrive in the receiver.
    fn asked(
        cx: &mut TestAppContext,
    ) -> (Entity<PairingScreen>, &mut VisualTestContext, Receiver<Msg>) {
        asked_with(cx, &asked_by("air", "air-13"))
    }

    fn asked_with<'a>(
        cx: &'a mut TestAppContext,
        snapshot: &Snapshot,
    ) -> (
        Entity<PairingScreen>,
        &'a mut VisualTestContext,
        Receiver<Msg>,
    ) {
        let (sent, messages) = mpsc::channel();
        cx.update(|cx| {
            saseon::init(cx);
            cx.set_global(Theme::new(&Scheme::SASEON, ThemeMode::Light));
            saseon::app::install(cx, saseon::app::Commands::new("Burrow"));
        });
        let (screen, window) = cx.add_window_view(|window, cx| {
            let mut screen = PairingScreen::new(
                move |msg| sent.send(msg).expect("the test is listening"),
                window,
                cx,
            );
            screen.show(snapshot, cx);
            screen
        });
        window.run_until_parked();
        (screen, window, messages)
    }

    fn typed(screen: &Entity<PairingScreen>, window: &mut VisualTestContext) -> String {
        screen.read_with(window, |screen, cx| {
            screen.code.read(cx).unmask_value().to_string()
        })
    }

    #[saseon::test]
    fn the_code_has_the_focus_when_the_dialog_comes(cx: &mut TestAppContext) {
        let (screen, window, _) = asked(cx);

        let focused =
            window.update(|window, cx| screen.read(cx).code.focus_handle(cx).is_focused(window));

        assert!(focused);
    }

    #[saseon::test]
    fn the_sixth_digit_sends_the_code_and_empties_the_field(cx: &mut TestAppContext) {
        let (screen, window, messages) = asked(cx);

        window.simulate_keystrokes("4 8 2 9 1");
        assert!(messages.try_iter().next().is_none());
        assert_eq!(typed(&screen, window), "48291");
        window.simulate_keystrokes("3");

        assert_eq!(
            messages.try_iter().collect::<Vec<_>>(),
            [Msg::EnterPairingCode {
                computer: id("air"),
                code: pairing_code(482_913),
                replacing: None,
            }]
        );
        assert_eq!(typed(&screen, window), "");
    }

    #[saseon::test]
    fn backspace_takes_a_digit_back_and_other_keys_type_nothing(cx: &mut TestAppContext) {
        let (screen, window, messages) = asked(cx);

        window.simulate_keystrokes("1 2 backspace a space");
        window.simulate_input("$");
        window.simulate_keystrokes("3");

        assert_eq!(typed(&screen, window), "13");
        assert!(messages.try_iter().next().is_none());
    }

    /// The keys of the Edit menu, whose items send the same.
    #[saseon::test]
    fn the_code_is_edited_as_any_text(cx: &mut TestAppContext) {
        let (screen, window, messages) = asked(cx);
        let main = if cfg!(target_os = "macos") {
            "cmd"
        } else {
            "ctrl"
        };
        let press = |window: &mut VisualTestContext, key: &str| {
            window.simulate_keystrokes(&format!("{main}-{key}"));
        };

        window.simulate_keystrokes("4 8 2");
        press(window, "a");
        press(window, "x");
        assert_eq!(typed(&screen, window), "");
        press(window, "z");
        assert_eq!(typed(&screen, window), "482", "undone");
        press(window, "c");
        assert!(messages.try_iter().next().is_none());
    }

    #[saseon::test]
    fn a_pasted_code_is_sent_however_it_is_written(cx: &mut TestAppContext) {
        let (screen, window, messages) = asked(cx);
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
            assert_eq!(typed(&screen, window), "");
        }
    }

    #[saseon::test]
    fn decline_says_no_to_the_computer_that_asks(cx: &mut TestAppContext) {
        let (_, window, messages) = asked(cx);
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
    fn the_focus_goes_between_the_code_and_decline(cx: &mut TestAppContext) {
        let (screen, window, messages) = asked(cx);
        let move_focus = |window: &mut VisualTestContext| {
            window.update(|window, cx| {
                screen.update(cx, |screen, cx| screen.move_focus(true, window, cx));
            });
        };

        move_focus(window);
        window.simulate_keystrokes("1");
        assert_eq!(typed(&screen, window), "", "Decline has the focus");
        move_focus(window);
        window.simulate_keystrokes("1");

        assert_eq!(typed(&screen, window), "1");
        assert!(messages.try_iter().next().is_none());
    }

    #[saseon::test]
    fn no_namesake_offers_nothing_to_replace(cx: &mut TestAppContext) {
        let (_, window, _) = asked(cx);

        assert!(window.debug_bounds("pairing-replace").is_none());
        assert!(window.debug_bounds("pairing-namesake").is_none());
    }

    #[saseon::test]
    fn the_code_replaces_the_namesake_only_once_the_user_says_so(cx: &mut TestAppContext) {
        let (_, window, messages) = asked_with(cx, &asked_with_namesake());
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
        let (_, window, messages) = asked_with(cx, &asked_with_namesake());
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
    fn the_focus_goes_round_the_code_the_offer_and_decline(cx: &mut TestAppContext) {
        let (screen, window, _) = asked_with(cx, &asked_with_namesake());
        let focused = |window: &mut VisualTestContext| {
            window.update(|window, cx| {
                let screen = screen.read(cx);
                // The offer is saseon's check box, which keeps its focus: it is the stop between the other two.
                if screen.code.focus_handle(cx).is_focused(window) {
                    Some(0)
                } else if screen.decline_focus.is_focused(window) {
                    Some(2)
                } else {
                    screen
                        .dialog_focus
                        .contains_focused(window, cx)
                        .then_some(1)
                }
            })
        };
        let move_focus = |window: &mut VisualTestContext, forward| {
            window.update(|window, cx| {
                screen.update(cx, |screen, cx| screen.move_focus(forward, window, cx));
            });
        };

        let mut stops = vec![focused(window)];
        for forward in [true, true, true, false] {
            move_focus(window, forward);
            stops.push(focused(window));
        }

        assert_eq!(stops, [Some(0), Some(1), Some(2), Some(0), Some(2)]);
    }

    #[saseon::test]
    fn another_namesake_takes_back_replacing(cx: &mut TestAppContext) {
        let (screen, window, _) = asked_with(cx, &asked_with_namesake());
        screen.update(window, |screen, _| screen.replacing = true);

        screen.update(window, |screen, cx| {
            screen.show(&asked_by("air", "air-13"), cx);
        });

        assert!(!screen.read_with(window, |screen, _| screen.replacing));
    }

    #[saseon::test]
    fn another_ask_starts_with_an_empty_code(cx: &mut TestAppContext) {
        let (screen, window, _) = asked(cx);
        window.simulate_keystrokes("1 2");

        let mini = asked_by("mini", "mac-mini");
        screen.update(window, |screen, cx| screen.show(&mini, cx));

        assert_eq!(typed(&screen, window), "");
    }

    #[saseon::test]
    fn the_same_ask_again_keeps_what_was_typed(cx: &mut TestAppContext) {
        let (screen, window, _) = asked(cx);
        window.simulate_keystrokes("1 2");

        let again = asked_by("air", "air-13");
        screen.update(window, |screen, cx| screen.show(&again, cx));

        assert_eq!(typed(&screen, window), "12");
    }
}
