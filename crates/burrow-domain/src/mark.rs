use std::fmt;

use serde::{Deserialize, Serialize};

/// What tells a place apart at a glance, its name covered: a shape while one is free, and then a number. It belongs to
/// the place, so a new name or another network never changes it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Mark {
    Steps,
    Ears,
    Peak,
    Clover,
    Fort,
    Spruce,
    Mushroom,
    Kite,
    Wing,
    Crown,
    Plus,
    Moon,
    /// For a place made once every shape was taken: one more than there are shapes, or higher.
    Number(u16),
}

impl Mark {
    /// Every shape, in the order they are offered.
    pub const SHAPES: [Self; 12] = [
        Self::Steps,
        Self::Ears,
        Self::Peak,
        Self::Clover,
        Self::Fort,
        Self::Spruce,
        Self::Mushroom,
        Self::Kite,
        Self::Wing,
        Self::Crown,
        Self::Plus,
        Self::Moon,
    ];
    const FIRST_NUMBER: u16 = 13;

    /// The mark to suggest beside `used`: the first shape none of them has, or the lowest number once all are taken.
    pub fn next(used: &[Self]) -> Self {
        Self::SHAPES
            .into_iter()
            .chain((Self::FIRST_NUMBER..u16::MAX).map(Self::Number))
            .find(|mark| !used.contains(mark))
            .unwrap_or(Self::Number(u16::MAX))
    }

    /// The mark `Display` calls so, in any case; `None` when there is none.
    pub fn from_name(name: &str) -> Option<Self> {
        let shape = Self::SHAPES
            .into_iter()
            .find(|shape| shape.to_string().eq_ignore_ascii_case(name));
        let number = || {
            let number = name.parse().ok()?;
            (number >= Self::FIRST_NUMBER).then_some(Self::Number(number))
        };
        shape.or_else(number)
    }
}

/// What it is called: the name of its shape, or its number.
impl fmt::Display for Mark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(number) => write!(f, "{number}"),
            shape => write!(f, "{shape:?}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_free_shape_is_suggested_and_a_number_once_none_is() {
        assert_eq!(Mark::next(&[]), Mark::Steps);
        assert_eq!(Mark::next(&[Mark::Steps, Mark::Peak]), Mark::Ears);

        let mut used = Mark::SHAPES.to_vec();
        assert_eq!(Mark::next(&used), Mark::Number(13));
        used.push(Mark::Number(13));
        used.push(Mark::Number(15));
        assert_eq!(Mark::next(&used), Mark::Number(14));
        used.retain(|mark| *mark != Mark::Moon);
        assert_eq!(Mark::next(&used), Mark::Moon, "a shape is free again");
    }

    #[test]
    fn a_mark_is_found_by_what_it_is_called() {
        for mark in Mark::SHAPES.into_iter().chain([Mark::Number(13)]) {
            assert_eq!(Mark::from_name(&mark.to_string()), Some(mark));
        }
        assert_eq!(Mark::Steps.to_string(), "Steps");
        assert_eq!(Mark::from_name("steps"), Some(Mark::Steps));
        for name in ["", "Pin", "12", "0", "-13", "70000", "13.0"] {
            assert_eq!(Mark::from_name(name), None, "{name:?}");
        }
    }
}
