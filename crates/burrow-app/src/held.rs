//! Keys, buttons and gestures that need keep-alives while the user pauses.

use burrow_domain::{Button, Input, KeyCode, OpenGesture, Press};

/// What is down. Nothing allocates once a few keys have been held: the lists keep their room when emptied.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub(crate) struct Held {
    keys: Vec<KeyCode>,
    buttons: Vec<Button>,
    gesture: OpenGesture,
}

impl Held {
    /// Records a step if it fits what is held. Once we let go, a repeat or an
    /// up has no matching press. Caps Lock tells its state even across a handover, so both states pass without a hold.
    pub(crate) fn note(&mut self, input: Input) -> bool {
        match input {
            Input::Gesture(step) => self.gesture.accept(step),
            Input::Key { key, press } if key != KeyCode::CAPS_LOCK => {
                note(&mut self.keys, key, press)
            }
            Input::Button { button, press } => note(&mut self.buttons, button, press),
            Input::KeyRepeat { key } => self.keys.contains(&key),
            Input::Key { .. }
            | Input::Motion { .. }
            | Input::Scroll { .. }
            | Input::Wheel { .. } => true,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.keys.is_empty() && self.buttons.is_empty() && !self.gesture.is_open()
    }

    pub(crate) fn clear(&mut self) {
        self.keys.clear();
        self.buttons.clear();
        self.gesture = OpenGesture::default();
    }
}

fn note<T: PartialEq>(held: &mut Vec<T>, it: T, press: Press) -> bool {
    match (press, held.iter().position(|down| *down == it)) {
        (Press::Down, None) => held.push(it),
        (Press::Up, Some(at)) => {
            held.swap_remove(at);
        }
        (Press::Down, Some(_)) | (Press::Up, None) => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The key that types "t" on a US layout.
    const T: KeyCode = match KeyCode::from_usage(0x17) {
        Some(key) => key,
        None => panic!("0x17 is a key"),
    };

    fn key(key: KeyCode, press: Press) -> Input {
        Input::Key { key, press }
    }

    #[test]
    fn a_key_is_held_from_its_down_to_its_up() {
        let mut held = Held::default();

        held.note(key(T, Press::Down));
        assert!(!held.is_empty());
        held.note(key(T, Press::Down));
        held.note(Input::KeyRepeat { key: T });
        held.note(key(T, Press::Up));

        assert!(
            held.is_empty(),
            "a second down and a repeat are the same key: {held:?}"
        );
    }

    #[test]
    fn a_repeat_alone_holds_nothing() {
        let mut held = Held::default();

        held.note(Input::KeyRepeat { key: T });

        assert!(held.is_empty());
    }

    #[test]
    fn a_button_is_held_until_its_up_and_motion_holds_nothing() {
        let mut held = Held::default();

        held.note(Input::Motion { dx: 1.0, dy: 0.0 });
        assert!(held.is_empty());
        held.note(Input::Button {
            button: Button::Left,
            press: Press::Down,
        });
        held.note(key(T, Press::Up));
        assert!(!held.is_empty(), "another key let go is not this button");
        held.note(Input::Button {
            button: Button::Left,
            press: Press::Up,
        });

        assert!(held.is_empty());
    }

    #[test]
    fn caps_lock_turned_on_is_not_held() {
        let mut held = Held::default();

        assert!(held.note(key(KeyCode::CAPS_LOCK, Press::Down)));
        assert!(held.is_empty());
        assert!(held.note(key(KeyCode::CAPS_LOCK, Press::Up)));

        assert!(held.is_empty());
    }

    #[test]
    fn clearing_lets_go_of_everything() {
        let mut held = Held::default();
        held.note(key(T, Press::Down));
        held.note(key(KeyCode::LEFT_SHIFT, Press::Down));

        held.clear();

        assert!(held.is_empty());
    }
}
