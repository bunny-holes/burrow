//! The release keys: left Control, Shift, Alt (Option) and Meta (Command, the Windows key) held together while captured
//! take the pointer and keyboard back to this computer. The adapter watches for them itself, so they work while the core
//! is busy (`PLAN.md` §0). The same keys as lan-mouse's.

use burrow_app::port::input_capture::Event;
use burrow_domain::{Input, KeyCode, Press};

const RELEASE_KEYS: [KeyCode; 4] = [
    KeyCode::LEFT_CONTROL,
    KeyCode::LEFT_SHIFT,
    KeyCode::LEFT_ALT,
    KeyCode::LEFT_META,
];

/// Which of the release keys are down in the capture now.
#[derive(Default, Debug)]
pub(crate) struct ReleaseKeys {
    down: [bool; RELEASE_KEYS.len()],
}

impl ReleaseKeys {
    /// Takes in what the capture told, and says whether it put the last of the release keys down. A capture's start and
    /// end let go of them all.
    pub(crate) fn completed_by(&mut self, event: &Event) -> bool {
        match *event {
            Event::Input(Input::Key { key, press }) => {
                let Some(index) = RELEASE_KEYS.iter().position(|release| *release == key) else {
                    return false;
                };
                let before = self.all_down();
                self.down[index] = press == Press::Down;
                !before && self.all_down()
            }
            Event::Crossed { .. } | Event::Released | Event::AccessLost(_) => {
                *self = Self::default();
                false
            }
            Event::Input(_) | Event::Reached { .. } | Event::OwnInput | Event::ScreenChanged(_) => {
                false
            }
        }
    }

    fn all_down(&self) -> bool {
        self.down.iter().all(|down| *down)
    }
}

#[cfg(test)]
mod tests {
    use burrow_domain::{Along, Edge};

    use super::*;

    fn key(key: KeyCode, press: Press) -> Event {
        Event::Input(Input::Key { key, press })
    }

    fn a() -> KeyCode {
        KeyCode::from_usage(0x04).expect("0x04 is a key")
    }

    /// Each release key going down, in order, and whether it completed them.
    fn press_all(keys: &mut ReleaseKeys) -> Vec<bool> {
        RELEASE_KEYS
            .iter()
            .map(|release| keys.completed_by(&key(*release, Press::Down)))
            .collect()
    }

    #[test]
    fn the_last_of_the_four_down_completes_them_in_any_order() {
        let mut keys = ReleaseKeys::default();
        assert_eq!(press_all(&mut keys), [false, false, false, true]);

        let mut backwards = ReleaseKeys::default();
        let told: Vec<bool> = RELEASE_KEYS
            .iter()
            .rev()
            .map(|release| backwards.completed_by(&key(*release, Press::Down)))
            .collect();
        assert_eq!(told, [false, false, false, true]);
    }

    #[test]
    fn they_complete_once_until_one_is_let_go() {
        let mut keys = ReleaseKeys::default();
        press_all(&mut keys);

        assert!(!keys.completed_by(&key(KeyCode::LEFT_META, Press::Down)));
        assert!(!keys.completed_by(&key(KeyCode::LEFT_META, Press::Up)));
        assert!(keys.completed_by(&key(KeyCode::LEFT_META, Press::Down)));
    }

    #[test]
    fn other_keys_and_the_right_hand_modifiers_do_not_count() {
        let mut keys = ReleaseKeys::default();
        let right_control = KeyCode::from_usage(0xE4).expect("right Control is a key");
        keys.completed_by(&key(KeyCode::LEFT_SHIFT, Press::Down));
        keys.completed_by(&key(KeyCode::LEFT_ALT, Press::Down));
        keys.completed_by(&key(KeyCode::LEFT_META, Press::Down));

        assert!(!keys.completed_by(&key(a(), Press::Down)));
        assert!(!keys.completed_by(&key(right_control, Press::Down)));
        assert!(!keys.completed_by(&Event::Input(Input::KeyRepeat {
            key: KeyCode::LEFT_META
        })));
        assert!(keys.completed_by(&key(KeyCode::LEFT_CONTROL, Press::Down)));
    }

    #[test]
    fn a_capture_starting_or_ending_lets_go_of_them() {
        for event in [
            Event::Released,
            Event::Crossed {
                edge: Edge::Right,
                along: Along::MIDDLE,
            },
        ] {
            let mut keys = ReleaseKeys::default();
            keys.completed_by(&key(KeyCode::LEFT_CONTROL, Press::Down));
            keys.completed_by(&key(KeyCode::LEFT_SHIFT, Press::Down));
            keys.completed_by(&key(KeyCode::LEFT_ALT, Press::Down));

            keys.completed_by(&event);

            assert!(
                !keys.completed_by(&key(KeyCode::LEFT_META, Press::Down)),
                "{event:?}"
            );
        }
    }
}
