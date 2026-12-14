//! Presentation transforms: whose mouse and keyboard drive which computer, as the pointer window says it, and what its
//! button sends.

use burrow_app::{InControl, Msg, Snapshot};

use super::ui::PointerState;

/// What the window says, or `None` while this computer's mouse and keyboard are its own: then it is not open.
pub(super) fn pointer_state(snapshot: &Snapshot) -> Option<PointerState> {
    let line = match &snapshot.in_control {
        InControl::Here => return None,
        InControl::Sending { to } => {
            format!("This computer’s mouse and keyboard are on {to}.")
        }
        InControl::Receiving { from } => format!("{from} is in control of this computer."),
    };
    Some(PointerState { line: line.into() })
}

/// The button's message: the core lets go, whichever way control went.
pub(super) fn bring_pointer_back() -> Msg {
    Msg::BringPointerBack
}

#[cfg(test)]
mod tests {
    use burrow_app::{DiscoveryStatus, InControl, InputStatus, ListeningStatus, Sharing};
    use burrow_testkit::build::{computer, fingerprint};

    use super::*;

    /// This computer alone, sharing, with control as given.
    fn snapshot(in_control: InControl) -> Snapshot {
        Snapshot {
            this_computer: computer("this", "this-mac"),
            this_fingerprint: fingerprint(1),
            sharing: Sharing::On,
            desk: Vec::new(),
            joins: Vec::new(),
            shelf: Vec::new(),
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
            input: InputStatus::Allowed,
            airdrop_notice: false,
            in_control,
        }
    }

    #[test]
    fn the_window_is_closed_while_the_mouse_and_keyboard_are_here() {
        assert_eq!(pointer_state(&snapshot(InControl::Here)), None);
    }

    #[test]
    fn the_window_says_where_the_pointer_went_or_who_drives_this_computer() {
        assert_eq!(
            pointer_state(&snapshot(InControl::Sending {
                to: "air-13".into()
            })),
            Some(PointerState {
                line: "This computer’s mouse and keyboard are on air-13.".into()
            })
        );
        assert_eq!(
            pointer_state(&snapshot(InControl::Receiving {
                from: "air-13".into()
            })),
            Some(PointerState {
                line: "air-13 is in control of this computer.".into()
            })
        );
    }

    #[test]
    fn the_button_asks_the_core_for_the_pointer_back() {
        assert_eq!(bring_pointer_back(), Msg::BringPointerBack);
    }
}
