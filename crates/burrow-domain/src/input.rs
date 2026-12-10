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

/// How far along an edge the pointer crossed, as a share of it in ten-thousandths: from the top of a left or right
/// edge, from the left of a top or bottom one. Screens differ in size, so computers tell each other shares.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Along(u16);

impl Along {
    pub const START: Self = Self(0);
    pub const END: Self = Self(Self::WHOLE);

    const WHOLE: u16 = 10_000;

    /// `None` above 10 000, as from the network.
    pub fn new(ten_thousandths: u16) -> Option<Self> {
        (ten_thousandths <= Self::WHOLE).then_some(Self(ten_thousandths))
    }

    pub fn ten_thousandths(self) -> u16 {
        self.0
    }

    /// `share` from 0 to 1, rounded to the nearest; outside it is clamped, and NaN is the start.
    pub fn from_share(share: f64) -> Self {
        if share.is_nan() {
            return Self::START;
        }
        // Clamped first, so the cast cannot leave the range of a share.
        Self((share.clamp(0.0, 1.0) * f64::from(Self::WHOLE)).round() as u16)
    }

    pub fn share(self) -> f64 {
        f64::from(self.0) / f64::from(Self::WHOLE)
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const EDGES: [Edge; 4] = [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom];

    #[test]
    fn the_opposite_edge_is_the_other_side_and_twice_is_where_it_began() {
        assert_eq!(Edge::Left.opposite(), Edge::Right);
        assert_eq!(Edge::Right.opposite(), Edge::Left);
        assert_eq!(Edge::Top.opposite(), Edge::Bottom);
        assert_eq!(Edge::Bottom.opposite(), Edge::Top);
        for edge in EDGES {
            assert_ne!(edge.opposite(), edge);
            assert_eq!(edge.opposite().opposite(), edge);
        }
    }

    #[test]
    fn along_is_made_only_up_to_ten_thousand() {
        assert_eq!(Along::new(0), Some(Along::START));
        assert_eq!(Along::new(10_000), Some(Along::END));
        assert_eq!(Along::new(10_001), None);
        assert_eq!(Along::new(u16::MAX), None);
        assert_eq!(Along::new(4_321).map(Along::ten_thousandths), Some(4_321));
    }

    #[test]
    fn a_share_is_rounded_to_the_nearest_ten_thousandth() {
        assert_eq!(Along::from_share(0.5).ten_thousandths(), 5_000);
        assert_eq!(Along::from_share(0.12344).ten_thousandths(), 1_234);
        assert_eq!(Along::from_share(0.12346).ten_thousandths(), 1_235);
        assert_eq!(Along::from_share(1.0), Along::END);
        assert_eq!(Along::from_share(0.0), Along::START);
    }

    #[test]
    fn a_share_outside_zero_to_one_is_clamped_and_nan_is_the_start() {
        assert_eq!(Along::from_share(-0.5), Along::START);
        assert_eq!(Along::from_share(f64::NEG_INFINITY), Along::START);
        assert_eq!(Along::from_share(1.5), Along::END);
        assert_eq!(Along::from_share(f64::INFINITY), Along::END);
        assert_eq!(Along::from_share(f64::NAN), Along::START);
    }

    #[test]
    fn the_buttons_have_their_evdev_codes() {
        assert_eq!(ButtonCode::LEFT, ButtonCode::new(0x110));
        assert_eq!(ButtonCode::RIGHT.get(), 0x111);
        assert_eq!(ButtonCode::MIDDLE.get(), 0x112);
        assert_eq!(KeyCode::new(30).get(), 30);
    }

    proptest! {
        #[test]
        fn a_share_and_its_along_turn_back_into_each_other(ten_thousandths in 0u16..=10_000) {
            let along = Along::new(ten_thousandths).expect("it is within the edge");

            prop_assert_eq!(Along::from_share(along.share()), along);
        }
    }
}
