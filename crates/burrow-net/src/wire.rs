//! The bytes of a message between computers: a frame is a 2-byte big-endian length, then the message in postcard.
//!
//! The types here are this crate's own, so the port's and the domain's carry no serde, and the bytes change only when
//! this file does. What comes in is a claim: the length is read before the body, and the values after it.

use burrow_app::port::transport::Message;
use burrow_domain::{Along, ButtonCode, Edge, Input, KeyCode, Press, ScrollAxis};
use serde::{Deserialize, Serialize};

/// The longest body a frame may have. The longest message is far shorter; this keeps a bad length from making the
/// reader wait for, or hold, more than a message ever needs.
pub(crate) const MAX_FRAME: usize = 256;

const HEADER: usize = 2;

#[derive(Debug, thiserror::Error)]
pub(crate) enum WireError {
    #[error("a frame of {0} bytes, which is no message's length")]
    Length(usize),
    #[error("not a message: {0}")]
    Unreadable(postcard::Error),
    #[error("bytes left after the message")]
    Trailing,
    #[error("{0} is out of range")]
    Value(&'static str),
}

/// `message` as a frame: its length, then its body.
pub(crate) fn frame(message: &Message) -> Vec<u8> {
    let body = postcard::to_stdvec(&Wire::from(*message)).expect("a message is always written");
    debug_assert!(body.len() <= MAX_FRAME, "a message is longer than a frame");
    let length = u16::try_from(body.len()).expect("a body is shorter than a frame");
    let mut frame = Vec::with_capacity(HEADER + body.len());
    frame.extend_from_slice(&length.to_be_bytes());
    frame.extend_from_slice(&body);
    frame
}

/// How long the body that follows `header` is. Read before the body, so a length no message has is refused before
/// any of it is waited for.
pub(crate) fn body_length(header: [u8; HEADER]) -> Result<usize, WireError> {
    let length = usize::from(u16::from_be_bytes(header));
    if length == 0 || length > MAX_FRAME {
        return Err(WireError::Length(length));
    }
    Ok(length)
}

/// The message in `body`, once every value in it is checked.
pub(crate) fn message(body: &[u8]) -> Result<Message, WireError> {
    let (wire, rest) = postcard::take_from_bytes::<Wire>(body).map_err(WireError::Unreadable)?;
    if !rest.is_empty() {
        return Err(WireError::Trailing);
    }
    wire.checked()
}

#[derive(Serialize, Deserialize)]
enum Wire {
    Enter { edge: WireEdge, along: u16 },
    Input(WireInput),
    ReachedEdge { edge: WireEdge, along: u16 },
    Leave,
}

#[derive(Serialize, Deserialize)]
enum WireEdge {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Serialize, Deserialize)]
enum WireInput {
    Motion { dx: f64, dy: f64 },
    Button { button: u32, press: WirePress },
    Scroll { axis: WireAxis, points: f64 },
    Wheel { axis: WireAxis, value120: i32 },
    Key { key: u32, press: WirePress },
}

#[derive(Serialize, Deserialize)]
enum WirePress {
    Down,
    Up,
}

#[derive(Serialize, Deserialize)]
enum WireAxis {
    Vertical,
    Horizontal,
}

impl From<Message> for Wire {
    fn from(message: Message) -> Self {
        match message {
            Message::Enter { edge, along } => Self::Enter {
                edge: edge.into(),
                along: along.ten_thousandths(),
            },
            Message::Input(input) => Self::Input(input.into()),
            Message::ReachedEdge { edge, along } => Self::ReachedEdge {
                edge: edge.into(),
                along: along.ten_thousandths(),
            },
            Message::Leave => Self::Leave,
        }
    }
}

impl From<Edge> for WireEdge {
    fn from(edge: Edge) -> Self {
        match edge {
            Edge::Left => Self::Left,
            Edge::Right => Self::Right,
            Edge::Top => Self::Top,
            Edge::Bottom => Self::Bottom,
        }
    }
}

impl From<WireEdge> for Edge {
    fn from(edge: WireEdge) -> Self {
        match edge {
            WireEdge::Left => Self::Left,
            WireEdge::Right => Self::Right,
            WireEdge::Top => Self::Top,
            WireEdge::Bottom => Self::Bottom,
        }
    }
}

impl From<Press> for WirePress {
    fn from(press: Press) -> Self {
        match press {
            Press::Down => Self::Down,
            Press::Up => Self::Up,
        }
    }
}

impl From<WirePress> for Press {
    fn from(press: WirePress) -> Self {
        match press {
            WirePress::Down => Self::Down,
            WirePress::Up => Self::Up,
        }
    }
}

impl From<ScrollAxis> for WireAxis {
    fn from(axis: ScrollAxis) -> Self {
        match axis {
            ScrollAxis::Vertical => Self::Vertical,
            ScrollAxis::Horizontal => Self::Horizontal,
        }
    }
}

impl From<WireAxis> for ScrollAxis {
    fn from(axis: WireAxis) -> Self {
        match axis {
            WireAxis::Vertical => Self::Vertical,
            WireAxis::Horizontal => Self::Horizontal,
        }
    }
}

impl From<Input> for WireInput {
    fn from(input: Input) -> Self {
        match input {
            Input::Motion { dx, dy } => Self::Motion { dx, dy },
            Input::Button { button, press } => Self::Button {
                button: button.get(),
                press: press.into(),
            },
            Input::Scroll { axis, points } => Self::Scroll {
                axis: axis.into(),
                points,
            },
            Input::Wheel { axis, value120 } => Self::Wheel {
                axis: axis.into(),
                value120,
            },
            Input::Key { key, press } => Self::Key {
                key: key.get(),
                press: press.into(),
            },
        }
    }
}

impl Wire {
    fn checked(self) -> Result<Message, WireError> {
        Ok(match self {
            Self::Enter { edge, along } => Message::Enter {
                edge: edge.into(),
                along: along_of(along)?,
            },
            Self::Input(input) => Message::Input(input.checked()?),
            Self::ReachedEdge { edge, along } => Message::ReachedEdge {
                edge: edge.into(),
                along: along_of(along)?,
            },
            Self::Leave => Message::Leave,
        })
    }
}

impl WireInput {
    fn checked(self) -> Result<Input, WireError> {
        Ok(match self {
            Self::Motion { dx, dy } => Input::Motion {
                dx: finite(dx, "a pointer movement")?,
                dy: finite(dy, "a pointer movement")?,
            },
            Self::Button { button, press } => Input::Button {
                button: ButtonCode::new(button),
                press: press.into(),
            },
            Self::Scroll { axis, points } => Input::Scroll {
                axis: axis.into(),
                points: finite(points, "a scroll")?,
            },
            Self::Wheel { axis, value120 } => Input::Wheel {
                axis: axis.into(),
                value120,
            },
            Self::Key { key, press } => Input::Key {
                key: KeyCode::new(key),
                press: press.into(),
            },
        })
    }
}

fn along_of(ten_thousandths: u16) -> Result<Along, WireError> {
    Along::new(ten_thousandths).ok_or(WireError::Value("a place along an edge"))
}

fn finite(number: f64, what: &'static str) -> Result<f64, WireError> {
    if number.is_finite() {
        Ok(number)
    } else {
        Err(WireError::Value(what))
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use burrow_domain::Press;

    use super::*;

    fn key_down() -> Message {
        Message::Input(Input::Key {
            key: KeyCode::new(30),
            press: Press::Down,
        })
    }

    /// One of each message, and every kind of input.
    fn every_message() -> Vec<(&'static str, Message)> {
        vec![
            (
                "enter",
                Message::Enter {
                    edge: Edge::Left,
                    along: Along::from_share(0.25),
                },
            ),
            (
                "motion",
                Message::Input(Input::Motion { dx: 3.5, dy: -1.0 }),
            ),
            (
                "button",
                Message::Input(Input::Button {
                    button: ButtonCode::LEFT,
                    press: Press::Down,
                }),
            ),
            (
                "scroll",
                Message::Input(Input::Scroll {
                    axis: ScrollAxis::Vertical,
                    points: -12.5,
                }),
            ),
            (
                "wheel",
                Message::Input(Input::Wheel {
                    axis: ScrollAxis::Horizontal,
                    value120: 120,
                }),
            ),
            ("key", key_down()),
            (
                "reached_edge",
                Message::ReachedEdge {
                    edge: Edge::Bottom,
                    along: Along::END,
                },
            ),
            ("leave", Message::Leave),
        ]
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().fold(String::new(), |mut text, byte| {
            write!(text, "{byte:02x}").expect("a string takes text");
            text
        })
    }

    /// What a reader does with a frame: its length first, then its body.
    fn read(frame: &[u8]) -> Result<Message, WireError> {
        let header = [frame[0], frame[1]];
        let length = body_length(header)?;
        message(&frame[HEADER..HEADER + length.min(frame.len() - HEADER)])
    }

    #[test]
    fn every_message_comes_back_as_it_was_framed() {
        for (name, sent) in every_message() {
            let frame = frame(&sent);

            let heard = read(&frame).expect("a frame just made is read");

            assert_eq!(heard, sent, "{name}");
            assert_eq!(
                HEADER + body_length([frame[0], frame[1]]).expect("a length"),
                frame.len(),
                "{name}: the header tells the body's length"
            );
        }
    }

    #[test]
    fn frames_are_pinned_byte_by_byte() {
        for (name, sent) in every_message() {
            insta::assert_snapshot!(name, hex(&frame(&sent)));
        }
    }

    #[test]
    fn a_length_no_message_has_is_refused_before_the_body() {
        assert!(matches!(body_length([0, 0]), Err(WireError::Length(0))));
        assert!(matches!(
            body_length([0x01, 0x01]),
            Err(WireError::Length(257))
        ));
        assert!(matches!(
            body_length([0xff, 0xff]),
            Err(WireError::Length(65535))
        ));
        assert_eq!(body_length([0x01, 0x00]).expect("256 is the most"), 256);
        assert_eq!(body_length([0x00, 0x01]).expect("1 is the least"), 1);
    }

    #[test]
    fn an_along_above_ten_thousand_is_refused() {
        let body = postcard::to_stdvec(&Wire::Enter {
            edge: WireEdge::Top,
            along: 10_001,
        })
        .expect("written");

        assert!(matches!(message(&body), Err(WireError::Value(_))));
    }

    #[test]
    fn a_pointer_movement_that_is_not_a_number_is_refused() {
        for (dx, dy) in [
            (f64::NAN, 0.0),
            (0.0, f64::INFINITY),
            (f64::NEG_INFINITY, 1.0),
        ] {
            let body =
                postcard::to_stdvec(&Wire::Input(WireInput::Motion { dx, dy })).expect("written");

            assert!(
                matches!(message(&body), Err(WireError::Value(_))),
                "{dx} {dy}"
            );
        }
        let scroll = postcard::to_stdvec(&Wire::Input(WireInput::Scroll {
            axis: WireAxis::Vertical,
            points: f64::NAN,
        }))
        .expect("written");
        assert!(matches!(message(&scroll), Err(WireError::Value(_))));
    }

    #[test]
    fn a_kind_of_message_nobody_knows_is_refused() {
        // Variant 4 is one past the last of `Wire`.
        assert!(matches!(message(&[4]), Err(WireError::Unreadable(_))));
        assert!(matches!(
            message(&[0xff, 0x01]),
            Err(WireError::Unreadable(_))
        ));
    }

    #[test]
    fn a_body_that_stops_short_is_refused() {
        let frame = frame(&every_message()[1].1);

        assert!(matches!(
            message(&frame[HEADER..frame.len() - 1]),
            Err(WireError::Unreadable(_))
        ));
    }

    #[test]
    fn bytes_left_after_a_message_are_refused() {
        let mut body = frame(&Message::Leave)[HEADER..].to_vec();
        body.push(0);

        assert!(matches!(message(&body), Err(WireError::Trailing)));
    }

    #[test]
    fn no_message_is_longer_than_a_frame() {
        for (name, sent) in every_message() {
            assert!(frame(&sent).len() - HEADER <= MAX_FRAME, "{name}");
        }
    }
}
