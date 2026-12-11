use burrow_app::{Msg, Snapshot};
use burrow_domain::{ComputerId, PairingCode};
use gpui::{
    ClickEvent, Context, FocusHandle, IntoElement, KeyDownEvent, Render, SharedString, Window, div,
};

use super::pairing_dialog_view::{PairingDialogActions, PairingDialogState, PairingDialogView};
use crate::pages::desk::api;

/// A computer that asks to pair, as the dialog shows it.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct PairingAskState {
    pub(crate) computer: ComputerId,
    pub(crate) name: SharedString,
    /// What is said of the wrong codes typed for it so far; none before the first.
    pub(crate) wrong: Option<SharedString>,
}

/// The pairing dialog over the window. It draws the last snapshot's ask and holds no rule: whether a code is right, and
/// how many tries are left, is the core's. The digits being typed are its own until the sixth, which sends the code; they
/// are never logged. It stands over whichever page is open, so the window places it.
pub(crate) struct PairingScreen {
    ask: Option<PairingAskState>,
    typed: String,
    code_focus: FocusHandle,
    decline_focus: FocusHandle,
    /// Set when an ask comes, so the frame that first draws it puts the focus in the code.
    focus_code: bool,
    to_core: Box<dyn Fn(Msg)>,
}

impl PairingScreen {
    pub(crate) fn new(to_core: impl Fn(Msg) + 'static, cx: &mut Context<Self>) -> Self {
        Self {
            ask: None,
            typed: String::new(),
            code_focus: cx.focus_handle(),
            decline_focus: cx.focus_handle(),
            focus_code: false,
            to_core: Box::new(to_core),
        }
    }

    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        let latest = api::pairing_ask_state(snapshot);
        let asker = |ask: &Option<PairingAskState>| ask.as_ref().map(|ask| ask.computer.clone());
        if asker(&self.ask) != asker(&latest) {
            self.typed.clear();
            self.focus_code = latest.is_some();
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
        self.typed.clear();
        cx.notify();
    }

    /// Tab and Shift-Tab while the dialog is open: the dialog keeps the focus, going between the code and Decline.
    pub(crate) fn move_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.code_focus.is_focused(window) {
            self.decline_focus.focus(window, cx);
        } else {
            self.code_focus.focus(window, cx);
        }
    }

    /// A digit adds to the code and Backspace takes the last one back; the sixth digit sends the code.
    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.modified() {
            return;
        }
        match keystroke.key.as_str() {
            "backspace" => {
                self.typed.pop();
            }
            digit if digit.len() == 1 && digit.bytes().all(|byte| byte.is_ascii_digit()) => {
                self.typed.push_str(digit);
                self.send_when_whole();
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn send_when_whole(&mut self) {
        let Some(ask) = &self.ask else { return };
        if self.typed.len() < PairingCode::DIGITS {
            return;
        }
        if let Some(code) = PairingCode::from_typed(&self.typed) {
            (self.to_core)(Msg::EnterPairingCode {
                computer: ask.computer.clone(),
                code,
            });
        }
        self.typed.clear();
    }

    fn actions(cx: &mut Context<Self>) -> PairingDialogActions {
        PairingDialogActions {
            on_key: Box::new(cx.listener(Self::key)),
            on_decline: Box::new(cx.listener(|pairing, _: &ClickEvent, _, cx| pairing.decline(cx))),
        }
    }
}

impl Render for PairingScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(ask) = self.ask.clone() else {
            return div().into_any_element();
        };
        if std::mem::take(&mut self.focus_code) {
            // The focus moves once this frame is drawn, since the code takes it only once it is in the frame.
            let code = self.code_focus.clone();
            window.defer(cx, move |window, cx| code.focus(window, cx));
        }
        PairingDialogView::new(
            PairingDialogState {
                name: ask.name,
                typed: SharedString::from(self.typed.clone()),
                wrong: ask.wrong,
            },
            Self::actions(cx),
        )
        .focus(&self.code_focus, &self.decline_focus)
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, Receiver};

    use burrow_app::{PairingAsk, State};
    use burrow_testkit::build::{computer, fingerprint, id, pairing_code};
    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
    use saseon::theme::{Look, Scheme, Theme};

    use super::*;

    fn asked_by(key: &str, name: &str) -> Snapshot {
        let mut snapshot = State::new(computer("studio", "studio-mac"), fingerprint(1)).snapshot();
        snapshot.pairing = Some(PairingAsk {
            computer: computer(key, name),
            wrong: 0,
        });
        snapshot
    }

    /// The dialog of air-13's ask, drawn alone; the messages it sends arrive in the receiver.
    fn asked(
        cx: &mut TestAppContext,
    ) -> (Entity<PairingScreen>, &mut VisualTestContext, Receiver<Msg>) {
        let snapshot = asked_by("air", "air-13");
        let (sent, messages) = mpsc::channel();
        cx.update(|cx| cx.set_global(Theme::new(&Scheme::SASEON, Look::Light)));
        let (screen, window) = cx.add_window_view(|_, cx| {
            let mut screen = PairingScreen::new(
                move |msg| sent.send(msg).expect("the test is listening"),
                cx,
            );
            screen.show(&snapshot, cx);
            screen
        });
        window.run_until_parked();
        (screen, window, messages)
    }

    fn typed(screen: &Entity<PairingScreen>, window: &mut VisualTestContext) -> String {
        screen.read_with(window, |screen, _| screen.typed.clone())
    }

    #[gpui::test]
    fn the_code_has_the_focus_when_the_dialog_comes(cx: &mut TestAppContext) {
        let (screen, window, _) = asked(cx);

        let focused = window.update(|window, cx| screen.read(cx).code_focus.is_focused(window));

        assert!(focused);
    }

    #[gpui::test]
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
            }]
        );
        assert_eq!(typed(&screen, window), "");
    }

    #[gpui::test]
    fn backspace_takes_a_digit_back_and_other_keys_type_nothing(cx: &mut TestAppContext) {
        let (screen, window, messages) = asked(cx);

        window.simulate_keystrokes("1 2 backspace a space shift-4 3");

        assert_eq!(typed(&screen, window), "13");
        assert!(messages.try_iter().next().is_none());
    }

    #[gpui::test]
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

    #[gpui::test]
    fn the_focus_goes_between_the_code_and_decline(cx: &mut TestAppContext) {
        let (screen, window, messages) = asked(cx);
        let move_focus = |window: &mut VisualTestContext| {
            window.update(|window, cx| {
                screen.update(cx, |screen, cx| screen.move_focus(window, cx));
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

    #[gpui::test]
    fn another_ask_starts_with_an_empty_code(cx: &mut TestAppContext) {
        let (screen, window, _) = asked(cx);
        window.simulate_keystrokes("1 2");

        let mini = asked_by("mini", "mac-mini");
        screen.update(window, |screen, cx| screen.show(&mini, cx));

        assert_eq!(typed(&screen, window), "");
    }

    #[gpui::test]
    fn the_same_ask_again_keeps_what_was_typed(cx: &mut TestAppContext) {
        let (screen, window, _) = asked(cx);
        window.simulate_keystrokes("1 2");

        let again = asked_by("air", "air-13");
        screen.update(window, |screen, cx| screen.show(&again, cx));

        assert_eq!(typed(&screen, window), "12");
    }
}
