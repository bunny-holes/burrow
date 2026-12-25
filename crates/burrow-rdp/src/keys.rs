//! What the user does, in the words of Remote Desktop. A key is told by where it is, as the PC keyboards of old numbered
//! them (scan code set 1), which the layout of the other computer turns into what it types.

use burrow_app::port::remote_screen::ScreenInput;
use burrow_domain::{Button, KeyCode, Press};
use ironrdp_input::{MouseButton, MousePosition, Operation, Scancode, WheelRotations};

/// What `input` is there: several turns for a wheel turned far or both ways at once, and nothing for a key PC keyboards
/// do not have.
pub(crate) fn operations(input: ScreenInput) -> Vec<Operation> {
    match input {
        ScreenInput::Point { x, y } => vec![Operation::MouseMove(MousePosition { x, y })],
        ScreenInput::Button { button, press } => {
            let button = mouse_button(button);
            vec![match press {
                Press::Down => Operation::MouseButtonPressed(button),
                Press::Up => Operation::MouseButtonReleased(button),
            }]
        }
        ScreenInput::Wheel { dx, dy } => wheel(dy, true).chain(wheel(dx, false)).collect(),
        ScreenInput::Key { key, press } => scan_code(key)
            .map(|code| match press {
                Press::Down => Operation::KeyPressed(code),
                Press::Up => Operation::KeyReleased(code),
            })
            .into_iter()
            .collect(),
    }
}

fn mouse_button(button: Button) -> MouseButton {
    match button {
        Button::Left => MouseButton::Left,
        Button::Right => MouseButton::Right,
        Button::Middle => MouseButton::Middle,
        Button::Back => MouseButton::X1,
        Button::Forward => MouseButton::X2,
    }
}

/// Two notches, which one message has room for.
const LONGEST_TURN: i32 = 240;

/// More in one step is a wheel nobody turned.
const LONGEST_STEP: i32 = 10 * LONGEST_TURN;

fn wheel(turned: i32, is_vertical: bool) -> impl Iterator<Item = Operation> {
    let mut left = turned.clamp(-LONGEST_STEP, LONGEST_STEP);
    std::iter::from_fn(move || {
        let turn = left.clamp(-LONGEST_TURN, LONGEST_TURN);
        left -= turn;
        (turn != 0).then_some(Operation::WheelRotations(WheelRotations {
            is_vertical,
            rotation_units: turn as i16,
        }))
    })
}

/// The scan code of a key, from its usage on the USB keyboard page. The table is Microsoft's "Keyboard scan code
/// specification"; an extended code has E0 before it on the wire of a real keyboard.
fn scan_code(key: KeyCode) -> Option<Scancode> {
    /// a to z.
    const LETTERS: [u8; 26] = [
        0x1e, 0x30, 0x2e, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17, 0x24, 0x25, 0x26, 0x32, 0x31, 0x18,
        0x19, 0x10, 0x13, 0x1f, 0x14, 0x16, 0x2f, 0x11, 0x2d, 0x15, 0x2c,
    ];
    let plain = |code| Some(Scancode::from_u8(false, code));
    let extended = |code| Some(Scancode::from_u8(true, code));
    let usage = key.usage();
    match usage {
        0x04..=0x1d => plain(LETTERS[usize::from(usage - 0x04)]),
        // 1 to 9 and 0, then the ten signs from Enter to the backslash.
        0x1e..=0x27 => plain((usage - 0x1e) as u8 + 0x02),
        0x28 => plain(0x1c),
        0x29 => plain(0x01),
        0x2a => plain(0x0e),
        0x2b => plain(0x0f),
        0x2c => plain(0x39),
        0x2d => plain(0x0c),
        0x2e => plain(0x0d),
        0x2f => plain(0x1a),
        0x30 => plain(0x1b),
        // The key beside Enter is the same one on every PC keyboard, whichever of its two usages it has.
        0x31 | 0x32 => plain(0x2b),
        0x33 => plain(0x27),
        0x34 => plain(0x28),
        0x35 => plain(0x29),
        0x36 => plain(0x33),
        0x37 => plain(0x34),
        0x38 => plain(0x35),
        0x39 => plain(0x3a),
        // F1 to F10, then F11 and F12.
        0x3a..=0x43 => plain((usage - 0x3a) as u8 + 0x3b),
        0x44 => plain(0x57),
        0x45 => plain(0x58),
        0x46 => extended(0x37),
        0x47 => plain(0x46),
        0x49 => extended(0x52),
        0x4a => extended(0x47),
        0x4b => extended(0x49),
        0x4c => extended(0x53),
        0x4d => extended(0x4f),
        0x4e => extended(0x51),
        0x4f => extended(0x4d),
        0x50 => extended(0x4b),
        0x51 => extended(0x50),
        0x52 => extended(0x48),
        // The number pad.
        0x53 => plain(0x45),
        0x54 => extended(0x35),
        0x55 => plain(0x37),
        0x56 => plain(0x4a),
        0x57 => plain(0x4e),
        0x58 => extended(0x1c),
        0x59 => plain(0x4f),
        0x5a => plain(0x50),
        0x5b => plain(0x51),
        0x5c => plain(0x4b),
        0x5d => plain(0x4c),
        0x5e => plain(0x4d),
        0x5f => plain(0x47),
        0x60 => plain(0x48),
        0x61 => plain(0x49),
        0x62 => plain(0x52),
        0x63 => plain(0x53),
        // The key between the left Shift and Z that keyboards outside America have.
        0x64 => plain(0x56),
        0x65 => extended(0x5d),
        // F13 to F23, then F24.
        0x68..=0x72 => plain((usage - 0x68) as u8 + 0x64),
        0x73 => plain(0x76),
        0xe0 => plain(0x1d),
        0xe1 => plain(0x2a),
        0xe2 => plain(0x38),
        0xe3 => extended(0x5b),
        // The right Control, and Hanja, which a Korean keyboard has in its place.
        0x91 | 0xe4 => extended(0x1d),
        0xe5 => plain(0x36),
        // The right Alt, and Hangul in its place.
        0x90 | 0xe6 => extended(0x38),
        0xe7 => extended(0x5c),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn code(usage: u16) -> Option<(bool, u8)> {
        scan_code(KeyCode::from_usage(usage).expect("a key")).map(Scancode::as_u8)
    }

    #[test]
    fn keys_have_the_codes_of_a_pc_keyboard() {
        // Spot checks against Microsoft's table: Q, 0, Enter, F10, Delete, keypad Enter, Right Alt, Windows.
        for (usage, expected) in [
            (0x14, (false, 0x10)),
            (0x27, (false, 0x0b)),
            (0x28, (false, 0x1c)),
            (0x43, (false, 0x44)),
            (0x4c, (true, 0x53)),
            (0x58, (true, 0x1c)),
            (0xe6, (true, 0x38)),
            (0xe3, (true, 0x5b)),
        ] {
            assert_eq!(code(usage), Some(expected), "{usage:#x}");
        }
        // The volume keys are no keys of a PC keyboard.
        assert_eq!(code(0x80), None);
    }

    #[test]
    fn no_two_keys_have_one_code_but_those_that_are_one_key() {
        let mut keys: BTreeMap<(bool, u8), Vec<u16>> = BTreeMap::new();
        for usage in 0..=0xff {
            if let Some(key) = KeyCode::from_usage(usage)
                && let Some(code) = scan_code(key)
            {
                keys.entry(code.as_u8()).or_default().push(usage);
            }
        }
        keys.retain(|_, usages| usages.len() > 1);
        // The backslash's two usages, and the keys a Korean keyboard has where others have the right Control and Alt.
        assert_eq!(
            keys.into_values().collect::<Vec<_>>(),
            [vec![0x31, 0x32], vec![0x91, 0xe4], vec![0x90, 0xe6]]
        );
    }

    #[test]
    fn a_wheel_turns_as_far_as_it_was_turned() {
        let turns = |dx, dy| -> Vec<_> {
            operations(ScreenInput::Wheel { dx, dy })
                .into_iter()
                .map(|operation| match operation {
                    Operation::WheelRotations(turn) => (turn.is_vertical, turn.rotation_units),
                    other => panic!("{other:?} is no turn"),
                })
                .collect()
        };
        assert_eq!(turns(0, 0), []);
        assert_eq!(turns(-7, 120), [(true, 120), (false, -7)]);
        assert_eq!(turns(0, -600), [(true, -240), (true, -240), (true, -120)]);
    }
}
