//! The keys and buttons held down in the input that went one way, so they can be let go and so the computer in control
//! knows to keep saying it is there.

use burrow_domain::{ButtonCode, Input, KeyCode, Press};

/// Caps Lock is a state, not a key held: a computer tells it as down until it is turned off. Left out, so turning it on
/// does not keep a computer saying it is there, and going quiet does not turn it off.
const CAPS_LOCK: KeyCode = KeyCode::new(58);

/// What is down. Nothing allocates once a few keys have been held: the lists keep their room when emptied.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub(crate) struct Held {
    keys: Vec<KeyCode>,
    buttons: Vec<ButtonCode>,
}

impl Held {
    /// Takes in what `input` presses or lets go of.
    pub(crate) fn note(&mut self, input: Input) {
        match input {
            Input::Key { key, press } if key != CAPS_LOCK => note(&mut self.keys, key, press),
            Input::Button { button, press } => note(&mut self.buttons, button, press),
            Input::Key { .. }
            | Input::Motion { .. }
            | Input::Scroll { .. }
            | Input::Wheel { .. }
            | Input::Modifiers { .. } => {}
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.keys.is_empty() && self.buttons.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.keys.clear();
        self.buttons.clear();
    }
}

fn note<T: PartialEq>(held: &mut Vec<T>, it: T, press: Press) {
    match press {
        Press::Down if !held.contains(&it) => held.push(it),
        Press::Down => {}
        Press::Up => held.retain(|down| *down != it),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: u32, press: Press) -> Input {
        Input::Key {
            key: KeyCode::new(code),
            press,
        }
    }

    #[test]
    fn a_key_is_held_from_its_down_to_its_up() {
        let mut held = Held::default();

        held.note(key(20, Press::Down));
        assert!(!held.is_empty());
        held.note(key(20, Press::Down));
        held.note(key(20, Press::Up));

        assert!(held.is_empty(), "a repeat is the same key: {held:?}");
    }

    #[test]
    fn a_button_is_held_until_its_up_and_motion_holds_nothing() {
        let mut held = Held::default();

        held.note(Input::Motion { dx: 1.0, dy: 0.0 });
        assert!(held.is_empty());
        held.note(Input::Button {
            button: ButtonCode::LEFT,
            press: Press::Down,
        });
        held.note(key(20, Press::Up));
        assert!(!held.is_empty(), "another key let go is not this button");
        held.note(Input::Button {
            button: ButtonCode::LEFT,
            press: Press::Up,
        });

        assert!(held.is_empty());
    }

    #[test]
    fn caps_lock_turned_on_is_not_held() {
        let mut held = Held::default();

        held.note(key(58, Press::Down));

        assert!(held.is_empty());
    }

    #[test]
    fn clearing_lets_go_of_everything() {
        let mut held = Held::default();
        held.note(key(20, Press::Down));
        held.note(key(42, Press::Down));

        held.clear();

        assert!(held.is_empty());
    }
}
