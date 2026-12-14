//! What the user does with the mouse, trackpad and keyboard, and where the pointer crosses between computers.

use serde::{Deserialize, Serialize};

use crate::Gesture;

/// A side of a computer's screen. The pointer leaves a screen over one of its sides for the computer placed next to it
/// on that side of the desk.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    /// The four sides, in this order.
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Top, Self::Bottom];

    /// The side of the next computer's screen that the pointer comes in over.
    #[must_use]
    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            Self::Top => Self::Bottom,
            Self::Bottom => Self::Top,
        }
    }
}

/// A key, by its usage on the keyboard page (0x07) of the USB HID usage tables, which every OS's end turns its own key
/// codes into, so two computers agree. A usage names a key by where it is, not by what it types: what a key types is up
/// to the layout of the computer it is put in.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct KeyCode(u16);

impl KeyCode {
    pub const CAPS_LOCK: Self = Self(0x39);
    pub const LEFT_CONTROL: Self = Self(0xE0);
    pub const LEFT_SHIFT: Self = Self(0xE1);
    /// Option on a Mac.
    pub const LEFT_ALT: Self = Self(0xE2);
    /// Command on a Mac, the Windows key on a PC: the HID tables call it GUI.
    pub const LEFT_META: Self = Self(0xE3);

    /// The key with this usage, or `None` where the keyboard page has no key: 0x00 to 0x03, which say there is no key or
    /// that the keyboard failed, 0xA5 to 0xAF, 0xDE and 0xDF, and above 0xE7.
    pub const fn from_usage(usage: u16) -> Option<Self> {
        match usage {
            0x04..=0xA4 | 0xB0..=0xDD | 0xE0..=0xE7 => Some(Self(usage)),
            _ => None,
        }
    }

    pub const fn usage(self) -> u16 {
        self.0
    }
}

/// A mouse button.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Button {
    Left,
    Right,
    /// Often the wheel pressed.
    Middle,
    /// The fourth button, which goes back in a browser.
    Back,
    /// The fifth button, which goes forward in a browser.
    Forward,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    Down,
    Up,
}

/// What the user did with the mouse, trackpad or keyboard of the computer in control, for the computer the pointer is on.
/// Scrolling is positive to the right and away from the user.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Input {
    /// The pointer moved by this much, in points, to the right and down. Relative: the receiving computer goes on from
    /// where its own cursor is (`PLAN.md` §0).
    Motion {
        dx: f64,
        dy: f64,
    },
    Button {
        button: Button,
        press: Press,
    },
    Key {
        key: KeyCode,
        press: Press,
    },
    /// The OS of the computer in control repeated a key held down. The computer the pointer is on puts it in as its own
    /// OS's repeat and never repeats a key by itself, so a held key types as often as where it is held.
    KeyRepeat {
        key: KeyCode,
    },
    /// A wheel turned by notches, in the 120ths Windows uses: one notch is 120. A precise touchpad turns it by less.
    Wheel {
        dx: i32,
        dy: i32,
    },
    /// Smooth scrolling, as a trackpad does it, in points.
    Scroll {
        dx: f64,
        dy: f64,
    },
    Gesture(Gesture),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_opposite_edge_is_the_other_side_and_twice_is_where_it_began() {
        assert_eq!(Edge::Left.opposite(), Edge::Right);
        assert_eq!(Edge::Right.opposite(), Edge::Left);
        assert_eq!(Edge::Top.opposite(), Edge::Bottom);
        assert_eq!(Edge::Bottom.opposite(), Edge::Top);
        for edge in Edge::ALL {
            assert_ne!(edge.opposite(), edge);
            assert_eq!(edge.opposite().opposite(), edge);
        }
    }

    #[test]
    fn a_key_is_a_usage_the_keyboard_page_has() {
        assert_eq!(KeyCode::from_usage(0x04).map(KeyCode::usage), Some(0x04));
        assert_eq!(KeyCode::from_usage(0xE7).map(KeyCode::usage), Some(0xE7));
        for none in [0x00, 0x03, 0xA5, 0xAF, 0xDE, 0xDF, 0xE8, 0xFF, 0x104] {
            assert_eq!(KeyCode::from_usage(none), None, "{none:#x}");
        }
    }

    #[test]
    fn the_named_keys_have_their_usages() {
        let named = [
            (KeyCode::CAPS_LOCK, 0x39),
            (KeyCode::LEFT_CONTROL, 0xE0),
            (KeyCode::LEFT_SHIFT, 0xE1),
            (KeyCode::LEFT_ALT, 0xE2),
            (KeyCode::LEFT_META, 0xE3),
        ];
        for (key, usage) in named {
            assert_eq!(KeyCode::from_usage(usage), Some(key));
        }
    }
}
