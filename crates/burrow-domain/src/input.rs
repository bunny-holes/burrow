//! What the user does with the mouse and keyboard, and where the pointer crosses between computers.

/// A side of a computer's screen. The pointer leaves a screen over one of its sides for the computer placed next to it
/// on that side of the desk.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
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

/// A key, by its Linux evdev code, which every OS's end uses (as lan-mouse's input-event does), so two computers agree.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct KeyCode(u32);

impl KeyCode {
    pub const fn new(code: u32) -> Self {
        Self(code)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

/// A mouse button, by its Linux evdev code: `BTN_LEFT` is 0x110.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ButtonCode(u32);

impl ButtonCode {
    pub const LEFT: Self = Self(0x110);
    pub const RIGHT: Self = Self(0x111);
    pub const MIDDLE: Self = Self(0x112);

    pub const fn new(code: u32) -> Self {
        Self(code)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    Down,
    Up,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScrollAxis {
    Vertical,
    Horizontal,
}

/// What the user did with the mouse or keyboard of the computer in control, for the computer the pointer is on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Input {
    /// The pointer moved by this much, in points. Relative: the receiving computer goes on from where its own cursor is
    /// (`PLAN.md` §0).
    Motion {
        dx: f64,
        dy: f64,
    },
    Button {
        button: ButtonCode,
        press: Press,
    },
    /// Smooth scrolling, as a trackpad does, in points.
    Scroll {
        axis: ScrollAxis,
        points: f64,
    },
    /// A wheel's notches, in the 120ths Windows and lan-mouse use: one notch is 120.
    Wheel {
        axis: ScrollAxis,
        value120: i32,
    },
    Key {
        key: KeyCode,
        press: Press,
    },
    /// Which modifier keys are held, as XKB masks, as lan-mouse sends them: the macOS end needs them to give a key its
    /// modifiers.
    Modifiers {
        depressed: u32,
        latched: u32,
        locked: u32,
        group: u32,
    },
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
    fn the_buttons_have_their_evdev_codes() {
        assert_eq!(ButtonCode::LEFT, ButtonCode::new(0x110));
        assert_eq!(ButtonCode::RIGHT.get(), 0x111);
        assert_eq!(ButtonCode::MIDDLE.get(), 0x112);
        assert_eq!(KeyCode::new(30).get(), 30);
    }
}
