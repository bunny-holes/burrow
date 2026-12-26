//! What the user does, in the words of the core: keys by their place on the keyboard, and the wheel in 120ths of a
//! notch.

use burrow_domain::{Button, KeyCode, Press};
use saseon::{Capslock, Keystroke, Modifiers, MouseButton, NavigationDirection, ScrollDelta};

/// The key of a keystroke. Where the system says which key was pressed (`pressed`, its usage on the USB keyboard page)
/// it is that one, whatever the layout or input method here makes of it. Elsewhere it is the one that types this on a US
/// keyboard, which is the place most layouts share. None for a key no keyboard page has.
pub(super) fn key_of(keystroke: &Keystroke, pressed: Option<u16>) -> Option<KeyCode> {
    KeyCode::from_usage(pressed.or_else(|| usage_of(&keystroke.key))?)
}

/// The usage of the key that types `name` on a US keyboard, with Shift or without.
fn usage_of(name: &str) -> Option<u16> {
    /// The keys from 1 to the slash, in the order of their usages from 0x1E: without Shift, and with it.
    const SIGNS: [(&str, &str); 27] = [
        ("1", "!"),
        ("2", "@"),
        ("3", "#"),
        ("4", "$"),
        ("5", "%"),
        ("6", "^"),
        ("7", "&"),
        ("8", "*"),
        ("9", "("),
        ("0", ")"),
        ("enter", "\n"),
        ("escape", ""),
        ("backspace", ""),
        ("tab", "\t"),
        ("space", " "),
        ("-", "_"),
        ("=", "+"),
        ("[", "{"),
        ("]", "}"),
        ("\\", "|"),
        // A key beside Enter that a US keyboard has not.
        ("", ""),
        (";", ":"),
        ("'", "\""),
        ("`", "~"),
        (",", "<"),
        (".", ">"),
        ("/", "?"),
    ];
    /// From Insert, in the order of their usages from 0x49.
    const MOVES: [&str; 10] = [
        "insert", "home", "pageup", "delete", "end", "pagedown", "right", "left", "down", "up",
    ];
    let mut letters = name.chars();
    if let (Some(letter), None) = (letters.next(), letters.next())
        && letter.is_ascii_alphabetic()
    {
        return Some(0x04 + u16::from(letter.to_ascii_lowercase() as u8 - b'a'));
    }
    let at = |place: Option<usize>, first: u16| Some(first + u16::try_from(place?).ok()?);
    if name.is_empty() {
        return None;
    }
    at(
        SIGNS
            .iter()
            .position(|(plain, shifted)| [*plain, *shifted].contains(&name)),
        0x1e,
    )
    .or_else(|| at(MOVES.iter().position(|key| *key == name), 0x49))
    .or_else(|| match name.strip_prefix('f')?.parse().ok()? {
        number @ 1..=12 => Some(0x39 + number),
        number @ 13..=24 => Some(0x68 - 13 + number),
        _ => None,
    })
    .or_else(|| (name == "menu").then_some(0x65))
}

/// The modifiers that are down, as the screen was told. A window is told only which kinds are down, not which keys.
#[derive(Default)]
pub(super) struct ModifiersDown {
    keys: Vec<KeyCode>,
    caps_lock: Option<bool>,
}

impl ModifiersDown {
    /// Forgets them all, as when the keyboard leaves the screen and everything is lifted there.
    pub(super) fn clear(&mut self) {
        self.keys.clear();
        self.caps_lock = None;
    }

    /// The modifiers changed to `now`: what went down and what came up. `pressed` is the key that did it, where the
    /// system says so; elsewhere it is taken for the left one of its kind.
    pub(super) fn changed(
        &mut self,
        now: Modifiers,
        caps_lock: Capslock,
        pressed: Option<u16>,
    ) -> Vec<(KeyCode, Press)> {
        let pressed = pressed.and_then(KeyCode::from_usage);
        let caps_before = self.caps_lock.replace(caps_lock.on);
        let caps_changed = match pressed {
            Some(which) => which == KeyCode::CAPS_LOCK,
            None => caps_before.is_some_and(|before| before != caps_lock.on),
        };
        if caps_changed {
            // It locks where it is pressed, and says so once: there it goes down and comes up.
            return [Press::Down, Press::Up]
                .map(|press| (KeyCode::CAPS_LOCK, press))
                .to_vec();
        }
        let kinds = [
            (now.control, KeyCode::LEFT_CONTROL),
            (now.shift, KeyCode::LEFT_SHIFT),
            (now.alt, KeyCode::LEFT_ALT),
            (now.platform, KeyCode::LEFT_META),
        ];
        let mut turned = Vec::new();
        for (holds, left) in kinds {
            // The right one of each kind is four after the left.
            let is_of_kind =
                |key: &KeyCode| [left.usage(), left.usage() + 4].contains(&key.usage());
            let one = pressed.filter(is_of_kind);
            if !holds {
                let (lifted, still_down) = self.keys.drain(..).partition(is_of_kind);
                self.keys = still_down;
                turned.extend(
                    Vec::from_iter(lifted)
                        .into_iter()
                        .map(|key| (key, Press::Up)),
                );
            } else if let Some(key) = one {
                if let Some(at) = self.keys.iter().position(|down| *down == key) {
                    // The other one of its kind is still down.
                    self.keys.remove(at);
                    turned.push((key, Press::Up));
                } else {
                    self.keys.push(key);
                    turned.push((key, Press::Down));
                }
            } else if pressed.is_none() && !self.keys.iter().any(is_of_kind) {
                self.keys.push(left);
                turned.push((left, Press::Down));
            }
        }
        turned
    }
}

pub(super) fn button_of(button: MouseButton) -> Button {
    match button {
        MouseButton::Left => Button::Left,
        MouseButton::Right => Button::Right,
        MouseButton::Middle => Button::Middle,
        MouseButton::Navigate(NavigationDirection::Back) => Button::Back,
        MouseButton::Navigate(NavigationDirection::Forward) => Button::Forward,
    }
}

/// A notch of the wheel, in the units of the other computer.
const NOTCH: f32 = 120.;
/// How far a notch scrolls, in points: what smooth scrolling is measured against, as when the pointer itself crosses.
const POINTS_PER_NOTCH: f32 = 40.;
/// How many lines this system makes of a notch.
const LINES_PER_NOTCH: f32 = if cfg!(target_os = "macos") { 1. } else { 3. };

/// Turns scrolling here into the turns of a wheel there, which are whole 120ths: what is left over goes with the next.
#[derive(Default)]
pub(super) struct Wheel {
    left_over: (f32, f32),
}

impl Wheel {
    /// How far the wheel turned to the right and away from the user. Content that goes right or down here is a wheel
    /// turned to the left or away.
    pub(super) fn turn(&mut self, delta: ScrollDelta) -> (i32, i32) {
        let (x, y) = match delta {
            ScrollDelta::Pixels(by) => (
                f32::from(by.x) / POINTS_PER_NOTCH,
                f32::from(by.y) / POINTS_PER_NOTCH,
            ),
            ScrollDelta::Lines(by) => (by.x / LINES_PER_NOTCH, by.y / LINES_PER_NOTCH),
        };
        let mut whole = |notches: f32, left_over: fn(&mut (f32, f32)) -> &mut f32| {
            let left = left_over(&mut self.left_over);
            let turned = *left + notches * NOTCH;
            *left = turned.fract();
            turned.trunc() as i32
        };
        (whole(-x, |left| &mut left.0), whole(y, |left| &mut left.1))
    }
}

#[cfg(test)]
mod tests {
    use saseon::{point, px};

    use super::*;

    fn typed(key: &str) -> Option<u16> {
        let keystroke = Keystroke {
            key: key.to_owned(),
            ..Keystroke::default()
        };
        key_of(&keystroke, None).map(KeyCode::usage)
    }

    #[test]
    fn a_key_is_the_one_the_system_says_was_pressed() {
        // The key with ㅁ and a on it, which a French keyboard types q with.
        let keystroke = Keystroke {
            key: "q".to_owned(),
            ..Keystroke::default()
        };
        let key = |pressed| key_of(&keystroke, pressed).map(KeyCode::usage);

        assert_eq!(key(Some(0x04)), Some(0x04));
        assert_eq!(key(None), Some(0x14));
    }

    #[test]
    fn elsewhere_a_key_is_the_one_a_us_keyboard_types_it_with() {
        for (name, usage) in [
            ("a", 0x04),
            ("z", 0x1d),
            ("1", 0x1e),
            ("0", 0x27),
            (")", 0x27),
            ("enter", 0x28),
            ("space", 0x2c),
            ("-", 0x2d),
            ("|", 0x31),
            (";", 0x33),
            ("?", 0x38),
            ("f1", 0x3a),
            ("f12", 0x45),
            ("f13", 0x68),
            ("f24", 0x73),
            ("insert", 0x49),
            ("delete", 0x4c),
            ("up", 0x52),
            ("menu", 0x65),
        ] {
            assert_eq!(typed(name), Some(usage), "{name}");
        }
        for name in ["", "f0", "f25", "한", "back"] {
            assert_eq!(typed(name), None, "{name}");
        }
    }

    fn shift(shift: bool) -> Modifiers {
        Modifiers {
            shift,
            ..Modifiers::default()
        }
    }

    const OFF: Capslock = Capslock { on: false };
    const LEFT: KeyCode = KeyCode::LEFT_SHIFT;
    const RIGHT: Option<u16> = Some(0xe5);

    #[test]
    fn the_left_and_the_right_of_a_kind_are_two_keys() {
        let right = KeyCode::from_usage(0xe5).expect("a key");
        let mut down = ModifiersDown::default();

        assert_eq!(
            down.changed(shift(true), OFF, Some(LEFT.usage())),
            [(LEFT, Press::Down)]
        );
        assert_eq!(
            down.changed(shift(true), OFF, RIGHT),
            [(right, Press::Down)]
        );
        // One of them comes up while the other is held, and then that one.
        assert_eq!(
            down.changed(shift(true), OFF, Some(LEFT.usage())),
            [(LEFT, Press::Up)]
        );
        assert_eq!(down.changed(shift(false), OFF, RIGHT), [(right, Press::Up)]);
    }

    #[test]
    fn a_kind_alone_is_taken_for_its_left_key() {
        let mut down = ModifiersDown::default();

        assert_eq!(down.changed(shift(true), OFF, None), [(LEFT, Press::Down)]);
        assert_eq!(down.changed(shift(true), OFF, None), []);
        assert_eq!(down.changed(shift(false), OFF, None), [(LEFT, Press::Up)]);
    }

    /// The screen was told of none that was down before the keyboard came to it.
    #[test]
    fn one_that_was_down_before_only_comes_up() {
        let mut down = ModifiersDown::default();
        down.changed(shift(true), OFF, Some(LEFT.usage()));
        down.clear();

        assert_eq!(down.changed(shift(false), OFF, Some(LEFT.usage())), []);
    }

    #[test]
    fn caps_lock_goes_down_and_comes_up_each_time_it_turns() {
        let pressed = [
            (KeyCode::CAPS_LOCK, Press::Down),
            (KeyCode::CAPS_LOCK, Press::Up),
        ];
        let mut down = ModifiersDown::default();
        for on in [true, false] {
            assert_eq!(
                down.changed(shift(false), Capslock { on }, Some(0x39)),
                pressed
            );
        }
        // Where the system does not say which key it was, the light does.
        let mut down = ModifiersDown::default();
        assert_eq!(down.changed(shift(false), OFF, None), []);
        assert_eq!(
            down.changed(shift(false), Capslock { on: true }, None),
            pressed
        );
    }

    #[test]
    fn smooth_scrolling_adds_up_to_notches() {
        let mut wheel = Wheel::default();
        let points = |x: f32, y: f32| ScrollDelta::Pixels(point(px(x), px(y)));

        assert_eq!(wheel.turn(points(0., 40.)), (0, 120));
        assert_eq!(wheel.turn(points(-10., 0.)), (30, 0));
        // A tenth of a point is under a 120th, and four of them are over one.
        let turned: i32 = (0..40).map(|_| wheel.turn(points(0., -0.1)).1).sum();
        assert_eq!(turned, -11, "and nearly a 120th left over");
        assert_eq!(wheel.turn(points(0., -0.1)).1, -1);
    }

    #[test]
    fn a_notch_is_a_notch() {
        let lines = ScrollDelta::Lines(point(0., LINES_PER_NOTCH));
        assert_eq!(Wheel::default().turn(lines), (0, 120));
    }
}
