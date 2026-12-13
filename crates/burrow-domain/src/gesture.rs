//! Trackpad gestures as the fingers move. One continuous gesture can be open at a time.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GesturePhase {
    Began,
    Changed,
    Ended,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemMotion {
    /// Positive toward the desktop on the right (fingers moving left).
    Horizontal,
    /// Positive up, toward the window overview.
    Vertical,
    /// Positive when the fingers spread, negative when they pinch.
    Pinch,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    System {
        motion: SystemMotion,
        phase: GesturePhase,
        /// Signed travel since the beginning. One is a full transition.
        progress: f64,
        /// Transitions per second on release, zero when unknown.
        velocity: f64,
    },
    Magnify {
        phase: GesturePhase,
        /// Fraction since the last step. A change of 0.1 enlarges by ten percent.
        delta: f64,
    },
    Rotate {
        phase: GesturePhase,
        /// Change since the last step, positive counterclockwise.
        degrees: f64,
    },
    /// A single zoom at the pointer, with no further steps.
    SmartZoom,
}

impl Gesture {
    /// Bounds for a single sample. A magnification of -1 would shrink the content to nothing.
    pub fn is_valid(self) -> bool {
        match self {
            Self::System {
                progress, velocity, ..
            } => progress.abs() <= 8.0 && velocity.abs() <= 100.0,
            Self::Magnify { delta, .. } => delta > -1.0 && delta <= 4.0,
            Self::Rotate { degrees, .. } => degrees.abs() <= 180.0,
            Self::SmartZoom => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    System(SystemMotion),
    Magnify,
    Rotate,
}

/// The gesture this computer has begun sending or receiving since control last moved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OpenGesture(Option<Kind>);

impl OpenGesture {
    pub fn is_open(self) -> bool {
        self.0.is_some()
    }

    /// Only a matching change or finish may follow a beginning. A rejected step changes nothing.
    pub fn accept(&mut self, step: Gesture) -> bool {
        if !step.is_valid() {
            return false;
        }
        let (kind, phase) = match step {
            Gesture::System { motion, phase, .. } => (Kind::System(motion), phase),
            Gesture::Magnify { phase, .. } => (Kind::Magnify, phase),
            Gesture::Rotate { phase, .. } => (Kind::Rotate, phase),
            Gesture::SmartZoom => return !self.is_open(),
        };
        match phase {
            GesturePhase::Began if !self.is_open() => self.0 = Some(kind),
            GesturePhase::Changed => return self.0 == Some(kind),
            GesturePhase::Ended | GesturePhase::Cancelled if self.0 == Some(kind) => self.0 = None,
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gestures_have_finite_human_ranges() {
        let phase = GesturePhase::Changed;
        let swipe = |progress, velocity| Gesture::System {
            motion: SystemMotion::Horizontal,
            phase,
            progress,
            velocity,
        };
        let pinch = |delta| Gesture::Magnify { phase, delta };
        let rotate = |degrees| Gesture::Rotate { phase, degrees };
        for n in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 181.0, -181.0] {
            assert!(!swipe(n, 0.0).is_valid());
            assert!(!swipe(0.0, n).is_valid());
            assert!(!pinch(n).is_valid());
            assert!(!rotate(n).is_valid());
        }
        assert!(swipe(-8.0, 100.0).is_valid());
        assert!(!swipe(8.01, 0.0).is_valid());
        assert!(!swipe(0.0, -100.01).is_valid());
        assert!(pinch(4.0).is_valid());
        assert!(!pinch(-1.0).is_valid());
        assert!(!pinch(4.01).is_valid());
        assert!(rotate(-180.0).is_valid());
    }

    #[test]
    fn only_the_open_gesture_can_change_or_finish() {
        let mut open = OpenGesture::default();
        let swipe = |motion, phase| Gesture::System {
            motion,
            phase,
            progress: 0.25,
            velocity: 0.0,
        };
        let horizontal = |phase| swipe(SystemMotion::Horizontal, phase);
        assert!(!open.accept(horizontal(GesturePhase::Changed)));
        assert!(!open.accept(horizontal(GesturePhase::Ended)));
        assert!(open.accept(horizontal(GesturePhase::Began)));
        assert!(!open.accept(horizontal(GesturePhase::Began)));
        assert!(!open.accept(Gesture::SmartZoom));
        assert!(!open.accept(swipe(SystemMotion::Vertical, GesturePhase::Ended)));
        assert!(open.accept(horizontal(GesturePhase::Changed)));
        assert!(open.accept(horizontal(GesturePhase::Cancelled)));
        assert!(!open.accept(horizontal(GesturePhase::Ended)));
        assert!(open.accept(Gesture::SmartZoom));
        assert!(!open.is_open());
    }
}
