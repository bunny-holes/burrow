//! Each stream starts with its tag. One stream carries every message, each a frame: its big-endian body length in two
//! bytes, then its postcard body. A clipboard has a stream of its own: what kind it is in one byte, its big-endian body
//! length in four, then the body as it is, so a picture goes out from, and comes in to, the bytes it is kept in.
//!
//! The types here are this crate's own, so the port's and the domain's carry no serde, and the bytes change only when
//! this file does. What comes in is a claim: the length is read before the body, and the values after it.

use std::net::IpAddr;

use burrow_app::port::transport::{Message, Trust};
use burrow_domain::{
    Along, Button, CLIPBOARD_LIMIT, Cell, CertificateDigest, ClipboardImage, ComputerName,
    Contents, Copied, Edge, Gesture, GesturePhase, IMAGE_LIMIT, Input, InputStatus, KeyCode, Os,
    PortNumber, Press, RemoteDesktopStatus, SystemMotion, TailscaleAddresses, TailscaleWay,
};
use bytes::Bytes;
use serde::{Deserialize, Serialize};

/// The longest body a frame may have. The longest message, a pairing with a name of 63 four-byte characters, is
/// shorter; this keeps a bad length from making the reader wait for, or hold, more than a message ever needs.
pub(crate) const MAX_FRAME: usize = 512;

pub(crate) const MESSAGES: u8 = 0;
pub(crate) const CLIPBOARDS: u8 = 1;
pub(crate) const HEADER: usize = 2;
/// The kind and the length before a clipboard's body.
pub(crate) const CLIPBOARD_HEADER: usize = 5;
const TOO_BIG_BODY: usize = size_of::<u64>();

#[derive(Debug, thiserror::Error)]
pub(crate) enum WireError {
    #[error("invalid frame length of {0} bytes")]
    Length(usize),
    #[error("unreadable frame body: {0}")]
    Unreadable(postcard::Error),
    #[error("bytes left after the frame body")]
    Trailing,
    #[error("{0} is out of range")]
    Value(&'static str),
}

/// `message` as a frame: its length, then its body.
pub(crate) fn frame(message: &Message) -> Vec<u8> {
    let body = postcard::to_stdvec(&Wire::from(message)).expect("a message is always written");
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

/// What a clipboard's body is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClipboardKind {
    Text,
    Image,
    TooBig,
}

impl ClipboardKind {
    const ALL: [Self; 3] = [Self::Text, Self::Image, Self::TooBig];

    fn byte(self) -> u8 {
        match self {
            Self::Text => 0,
            Self::Image => 1,
            Self::TooBig => 2,
        }
    }

    fn takes(self, length: usize) -> bool {
        match self {
            Self::Text => length <= CLIPBOARD_LIMIT,
            Self::Image => length <= IMAGE_LIMIT,
            Self::TooBig => length == TOO_BIG_BODY,
        }
    }
}

/// `copied` as its header and its body. The body is the text or the picture itself, not a copy.
pub(crate) fn clipboard_parts(copied: &Copied) -> ([u8; CLIPBOARD_HEADER], Bytes) {
    let (kind, body) = match copied {
        Copied::Whole(Contents::Text(text)) => {
            (ClipboardKind::Text, Bytes::from_owner(text.clone()))
        }
        Copied::Whole(Contents::Image(image)) => {
            (ClipboardKind::Image, Bytes::from_owner(image.clone()))
        }
        Copied::TooBig { bytes } => (
            ClipboardKind::TooBig,
            Bytes::copy_from_slice(&bytes.to_be_bytes()),
        ),
    };
    let length = u32::try_from(body.len()).expect("a clipboard's limit fits in four bytes");
    let [a, b, c, d] = length.to_be_bytes();
    ([kind.byte(), a, b, c, d], body)
}

/// The kind and length of the body that follows `header`. Read before the body, so a length its kind does not have is
/// refused before any of it is waited for.
pub(crate) fn clipboard_header(
    [kind, length @ ..]: [u8; CLIPBOARD_HEADER],
) -> Result<(ClipboardKind, usize), WireError> {
    let kind = ClipboardKind::ALL
        .into_iter()
        .find(|known| known.byte() == kind)
        .ok_or(WireError::Value("clipboard kind"))?;
    let length = u32::from_be_bytes(length) as usize;
    if !kind.takes(length) {
        return Err(WireError::Length(length));
    }
    Ok((kind, length))
}

/// The clipboard in `body`, which it keeps rather than copies.
pub(crate) fn clipboard(kind: ClipboardKind, body: Vec<u8>) -> Result<Copied, WireError> {
    match kind {
        ClipboardKind::Text => String::from_utf8(body)
            .map(Copied::from_text)
            .map_err(|_| WireError::Value("clipboard text")),
        ClipboardKind::Image => ClipboardImage::from_png(body)
            .map(|image| Copied::Whole(Contents::Image(image)))
            .map_err(|_| WireError::Value("clipboard picture")),
        ClipboardKind::TooBig => body
            .try_into()
            .map(u64::from_be_bytes)
            .ok()
            .filter(|&bytes| bytes > CLIPBOARD_LIMIT as u64)
            .map(|bytes| Copied::TooBig { bytes })
            .ok_or(WireError::Value("oversized clipboard length")),
    }
}

/// New kinds go at the end, so the ones before keep their bytes.
#[derive(Serialize, Deserialize)]
enum Wire<'a> {
    Enter {
        edge: WireEdge,
        along: f64,
    },
    Input(WireInput),
    ReachedEdge {
        edge: WireEdge,
        along: f64,
    },
    Leave,
    Probe(u64),
    Pair {
        name: &'a str,
        os: WireOs,
        cell: WireCell,
        trust: WireTrust,
    },
    Accepted,
    Decline,
    Unpair,
    Taken {
        cell: WireCell,
        by: &'a str,
    },
    Progress {
        probe: u64,
        put_in: bool,
    },
    Access(WireAccess),
    RemoteDesktop(WireRemoteDesktop),
    TurnOnRemoteDesktop,
    TriedRemoteDesktop(WireRemoteDesktop),
    OpenRemoteDesktop,
    RemoteDesktopShows(Option<[u8; 32]>),
    Trusts,
    AnswersAt(WireWay),
}

/// Where a computer answers over Tailscale: the bytes of its addresses there, and its port.
#[derive(Serialize, Deserialize)]
struct WireWay {
    ipv4: Option<[u8; 4]>,
    ipv6: Option<[u8; 16]>,
    port: u16,
}

#[derive(Serialize, Deserialize)]
enum WireRemoteDesktop {
    On,
    Off,
    HeldOff,
    NoHost,
    Unreadable,
}

#[derive(Serialize, Deserialize)]
enum WireAccess {
    Checking,
    Allowed,
    MissingAccessibility,
    MissingInputMonitoring,
    MissingBoth,
    Unavailable,
}

#[derive(Serialize, Deserialize)]
struct WireCell {
    column: u8,
    row: u8,
}

#[derive(Serialize, Deserialize)]
enum WireTrust {
    WaitsForCode,
    Given,
}

#[derive(Serialize, Deserialize)]
enum WireOs {
    Mac,
    Windows,
    Linux,
    Other,
}

#[derive(Serialize, Deserialize)]
enum WireEdge {
    Left,
    Right,
    Top,
    Bottom,
}

/// A key is its USB HID usage, as the domain has it.
#[derive(Serialize, Deserialize)]
enum WireInput {
    Motion {
        dx: f64,
        dy: f64,
    },
    Button {
        button: WireButton,
        press: WirePress,
    },
    Key {
        key: u16,
        press: WirePress,
    },
    KeyRepeat {
        key: u16,
    },
    Wheel {
        dx: i32,
        dy: i32,
    },
    Scroll {
        dx: f64,
        dy: f64,
    },
    Gesture(#[serde(with = "WireGesture")] Gesture),
}

// Pin the gesture tags and field order here without adding serde to the input types.
#[derive(Serialize, Deserialize)]
#[serde(remote = "Gesture")]
enum WireGesture {
    System {
        #[serde(with = "WireSystemMotion")]
        motion: SystemMotion,
        #[serde(with = "WireGesturePhase")]
        phase: GesturePhase,
        progress: f64,
        velocity: f64,
    },
    Magnify {
        #[serde(with = "WireGesturePhase")]
        phase: GesturePhase,
        delta: f64,
    },
    Rotate {
        #[serde(with = "WireGesturePhase")]
        phase: GesturePhase,
        degrees: f64,
    },
    SmartZoom,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "SystemMotion")]
enum WireSystemMotion {
    Horizontal,
    Vertical,
    Pinch,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "GesturePhase")]
enum WireGesturePhase {
    Began,
    Changed,
    Ended,
    Cancelled,
}

#[derive(Serialize, Deserialize)]
enum WireButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

#[derive(Serialize, Deserialize)]
enum WirePress {
    Down,
    Up,
}

impl<'a> From<&'a Message> for Wire<'a> {
    fn from(message: &'a Message) -> Self {
        match message {
            Message::Enter { edge, along } => Self::Enter {
                edge: (*edge).into(),
                along: along.fraction(),
            },
            Message::Input(input) => Self::Input((*input).into()),
            Message::ReachedEdge { edge, along } => Self::ReachedEdge {
                edge: (*edge).into(),
                along: along.fraction(),
            },
            Message::Leave => Self::Leave,
            Message::Probe(number) => Self::Probe(*number),
            Message::Progress { probe, put_in } => Self::Progress {
                probe: *probe,
                put_in: *put_in,
            },
            Message::Access(status) => Self::Access(match status {
                InputStatus::Checking => WireAccess::Checking,
                InputStatus::Allowed => WireAccess::Allowed,
                InputStatus::MissingAccessibility => WireAccess::MissingAccessibility,
                InputStatus::MissingInputMonitoring => WireAccess::MissingInputMonitoring,
                InputStatus::MissingBoth => WireAccess::MissingBoth,
                InputStatus::Unavailable => WireAccess::Unavailable,
            }),
            Message::RemoteDesktop(status) => Self::RemoteDesktop((*status).into()),
            Message::TurnOnRemoteDesktop => Self::TurnOnRemoteDesktop,
            Message::TriedRemoteDesktop(status) => Self::TriedRemoteDesktop((*status).into()),
            Message::OpenRemoteDesktop => Self::OpenRemoteDesktop,
            Message::RemoteDesktopShows(certificate) => {
                Self::RemoteDesktopShows(certificate.map(|digest| *digest.as_bytes()))
            }
            Message::Pair {
                name,
                os,
                cell,
                trust,
            } => Self::Pair {
                name: name.as_str(),
                os: (*os).into(),
                cell: (*cell).into(),
                trust: match trust {
                    Trust::WaitsForCode => WireTrust::WaitsForCode,
                    Trust::Given => WireTrust::Given,
                },
            },
            Message::Accepted => Self::Accepted,
            Message::Decline => Self::Decline,
            Message::Unpair => Self::Unpair,
            Message::Taken { cell, by } => Self::Taken {
                cell: (*cell).into(),
                by: by.as_str(),
            },
            Message::Trusts => Self::Trusts,
            Message::AnswersAt(way) => Self::AnswersAt((*way).into()),
        }
    }
}

impl From<TailscaleWay> for WireWay {
    fn from(way: TailscaleWay) -> Self {
        Self {
            ipv4: way.addresses.ipv4().map(|address| address.octets()),
            ipv6: way.addresses.ipv6().map(|address| address.octets()),
            port: way.port.get(),
        }
    }
}

impl WireWay {
    /// An address that is not Tailscale's is left out: nobody is to say whom this computer dials.
    fn checked(self) -> Result<TailscaleWay, WireError> {
        let ipv4 = self.ipv4.map(IpAddr::from);
        let ipv6 = self.ipv6.map(IpAddr::from);
        let addresses = TailscaleAddresses::from_claim(ipv4.into_iter().chain(ipv6));
        Ok(TailscaleWay {
            addresses: addresses.ok_or(WireError::Value("an address of Tailscale's"))?,
            port: PortNumber::new(self.port).ok_or(WireError::Value("a port"))?,
        })
    }
}

impl From<RemoteDesktopStatus> for WireRemoteDesktop {
    fn from(status: RemoteDesktopStatus) -> Self {
        match status {
            RemoteDesktopStatus::On => Self::On,
            RemoteDesktopStatus::Off => Self::Off,
            RemoteDesktopStatus::HeldOff => Self::HeldOff,
            RemoteDesktopStatus::NoHost => Self::NoHost,
            RemoteDesktopStatus::Unreadable => Self::Unreadable,
        }
    }
}

impl From<WireRemoteDesktop> for RemoteDesktopStatus {
    fn from(status: WireRemoteDesktop) -> Self {
        match status {
            WireRemoteDesktop::On => Self::On,
            WireRemoteDesktop::Off => Self::Off,
            WireRemoteDesktop::HeldOff => Self::HeldOff,
            WireRemoteDesktop::NoHost => Self::NoHost,
            WireRemoteDesktop::Unreadable => Self::Unreadable,
        }
    }
}

impl From<Cell> for WireCell {
    fn from(cell: Cell) -> Self {
        Self {
            column: cell.column(),
            row: cell.row(),
        }
    }
}

impl WireCell {
    fn checked(self) -> Result<Cell, WireError> {
        Cell::new(self.column, self.row).ok_or(WireError::Value("a cell"))
    }
}

impl From<Os> for WireOs {
    fn from(os: Os) -> Self {
        match os {
            Os::Mac => Self::Mac,
            Os::Windows => Self::Windows,
            Os::Linux => Self::Linux,
            Os::Other => Self::Other,
        }
    }
}

impl From<WireOs> for Os {
    fn from(os: WireOs) -> Self {
        match os {
            WireOs::Mac => Self::Mac,
            WireOs::Windows => Self::Windows,
            WireOs::Linux => Self::Linux,
            WireOs::Other => Self::Other,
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

impl From<Button> for WireButton {
    fn from(button: Button) -> Self {
        match button {
            Button::Left => Self::Left,
            Button::Right => Self::Right,
            Button::Middle => Self::Middle,
            Button::Back => Self::Back,
            Button::Forward => Self::Forward,
        }
    }
}

impl From<WireButton> for Button {
    fn from(button: WireButton) -> Self {
        match button {
            WireButton::Left => Self::Left,
            WireButton::Right => Self::Right,
            WireButton::Middle => Self::Middle,
            WireButton::Back => Self::Back,
            WireButton::Forward => Self::Forward,
        }
    }
}

impl From<Input> for WireInput {
    fn from(input: Input) -> Self {
        match input {
            Input::Motion { dx, dy } => Self::Motion { dx, dy },
            Input::Button { button, press } => Self::Button {
                button: button.into(),
                press: press.into(),
            },
            Input::Key { key, press } => Self::Key {
                key: key.usage(),
                press: press.into(),
            },
            Input::KeyRepeat { key } => Self::KeyRepeat { key: key.usage() },
            Input::Wheel { dx, dy } => Self::Wheel { dx, dy },
            Input::Scroll { dx, dy } => Self::Scroll { dx, dy },
            Input::Gesture(step) => Self::Gesture(step),
        }
    }
}

impl Wire<'_> {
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
            Self::Probe(number) => Message::Probe(number),
            Self::Progress { probe, put_in } => Message::Progress { probe, put_in },
            Self::Access(status) => Message::Access(match status {
                WireAccess::Checking => InputStatus::Checking,
                WireAccess::Allowed => InputStatus::Allowed,
                WireAccess::MissingAccessibility => InputStatus::MissingAccessibility,
                WireAccess::MissingInputMonitoring => InputStatus::MissingInputMonitoring,
                WireAccess::MissingBoth => InputStatus::MissingBoth,
                WireAccess::Unavailable => InputStatus::Unavailable,
            }),
            Self::RemoteDesktop(status) => Message::RemoteDesktop(status.into()),
            Self::TurnOnRemoteDesktop => Message::TurnOnRemoteDesktop,
            Self::TriedRemoteDesktop(status) => Message::TriedRemoteDesktop(status.into()),
            Self::OpenRemoteDesktop => Message::OpenRemoteDesktop,
            Self::RemoteDesktopShows(certificate) => {
                Message::RemoteDesktopShows(certificate.map(CertificateDigest::from_sha256))
            }
            // The name is what the other computer says it is called, cleaned like one heard nearby.
            Self::Pair {
                name,
                os,
                cell,
                trust,
            } => Message::Pair {
                name: ComputerName::from_claim(name).ok_or(WireError::Value("a computer name"))?,
                os: os.into(),
                cell: cell.checked()?,
                trust: match trust {
                    WireTrust::WaitsForCode => Trust::WaitsForCode,
                    WireTrust::Given => Trust::Given,
                },
            },
            Self::Accepted => Message::Accepted,
            Self::Decline => Message::Decline,
            Self::Unpair => Message::Unpair,
            // The name of the computer in the way is a claim too, cleaned the same way.
            Self::Taken { cell, by } => Message::Taken {
                cell: cell.checked()?,
                by: ComputerName::from_claim(by).ok_or(WireError::Value("a computer name"))?,
            },
            Self::Trusts => Message::Trusts,
            Self::AnswersAt(way) => Message::AnswersAt(way.checked()?),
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
                button: button.into(),
                press: press.into(),
            },
            Self::Key { key, press } => Input::Key {
                key: key_of(key)?,
                press: press.into(),
            },
            Self::KeyRepeat { key } => Input::KeyRepeat { key: key_of(key)? },
            Self::Wheel { dx, dy } => Input::Wheel { dx, dy },
            Self::Gesture(step) if step.is_valid() => Input::Gesture(step),
            Self::Gesture(_) => return Err(WireError::Value("a gesture")),
            Self::Scroll { dx, dy } => Input::Scroll {
                dx: finite(dx, "a scroll")?,
                dy: finite(dy, "a scroll")?,
            },
        })
    }
}

fn key_of(usage: u16) -> Result<KeyCode, WireError> {
    KeyCode::from_usage(usage).ok_or(WireError::Value("a key"))
}

/// A place along an edge is a fraction from 0 to 1; the sender measured it so, and anything else is not one.
fn along_of(along: f64) -> Result<Along, WireError> {
    (0.0..=1.0)
        .contains(&along)
        .then(|| Along::new(along))
        .flatten()
        .ok_or(WireError::Value("a place along an edge"))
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
    use burrow_testkit::build::png;

    use super::*;

    /// The key that types "a" on a US layout.
    fn a() -> KeyCode {
        KeyCode::from_usage(0x04).expect("0x04 is a key")
    }

    fn key_down() -> Message {
        Message::Input(Input::Key {
            key: a(),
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
                    along: Along::new(0.25).expect("a fraction"),
                },
            ),
            (
                "motion",
                Message::Input(Input::Motion { dx: 3.5, dy: -1.0 }),
            ),
            (
                "button",
                Message::Input(Input::Button {
                    button: Button::Left,
                    press: Press::Down,
                }),
            ),
            ("key", key_down()),
            ("key_repeat", Message::Input(Input::KeyRepeat { key: a() })),
            ("wheel", Message::Input(Input::Wheel { dx: 120, dy: -240 })),
            (
                "scroll",
                Message::Input(Input::Scroll { dx: 0.0, dy: -12.5 }),
            ),
            (
                "swipe_horizontal",
                Message::Input(Input::Gesture(Gesture::System {
                    motion: SystemMotion::Horizontal,
                    phase: GesturePhase::Ended,
                    progress: -0.75,
                    velocity: -2.5,
                })),
            ),
            (
                "swipe_vertical",
                Message::Input(Input::Gesture(Gesture::System {
                    motion: SystemMotion::Vertical,
                    phase: GesturePhase::Changed,
                    progress: 0.25,
                    velocity: 0.0,
                })),
            ),
            (
                "system_pinch",
                Message::Input(Input::Gesture(Gesture::System {
                    motion: SystemMotion::Pinch,
                    phase: GesturePhase::Cancelled,
                    progress: -0.25,
                    velocity: 0.0,
                })),
            ),
            (
                "magnify",
                Message::Input(Input::Gesture(Gesture::Magnify {
                    phase: GesturePhase::Began,
                    delta: 0.125,
                })),
            ),
            (
                "rotate",
                Message::Input(Input::Gesture(Gesture::Rotate {
                    phase: GesturePhase::Changed,
                    degrees: -4.5,
                })),
            ),
            (
                "smart_zoom",
                Message::Input(Input::Gesture(Gesture::SmartZoom)),
            ),
            (
                "reached_edge",
                Message::ReachedEdge {
                    edge: Edge::Bottom,
                    along: Along::END,
                },
            ),
            ("leave", Message::Leave),
            ("probe", Message::Probe(17)),
            (
                "progress",
                Message::Progress {
                    probe: 17,
                    put_in: true,
                },
            ),
            (
                "access",
                Message::Access(InputStatus::MissingInputMonitoring),
            ),
            (
                "remote_desktop",
                Message::RemoteDesktop(RemoteDesktopStatus::HeldOff),
            ),
            ("turn_on_remote_desktop", Message::TurnOnRemoteDesktop),
            (
                "tried_remote_desktop",
                Message::TriedRemoteDesktop(RemoteDesktopStatus::On),
            ),
            ("open_remote_desktop", Message::OpenRemoteDesktop),
            (
                "remote_desktop_shows",
                Message::RemoteDesktopShows(Some(CertificateDigest::from_sha256([0xc5; 32]))),
            ),
            (
                "pair",
                Message::Pair {
                    name: ComputerName::from_claim("Studio Mac").expect("a name"),
                    os: Os::Mac,
                    cell: Cell::new(3, 1).expect("on the board"),
                    trust: Trust::WaitsForCode,
                },
            ),
            (
                "pair_trusted",
                Message::Pair {
                    name: ComputerName::from_claim("Studio Mac").expect("a name"),
                    os: Os::Mac,
                    cell: Cell::new(3, 1).expect("on the board"),
                    trust: Trust::Given,
                },
            ),
            ("accepted", Message::Accepted),
            ("decline", Message::Decline),
            ("unpair", Message::Unpair),
            ("trusts", Message::Trusts),
            (
                "answers_at",
                Message::AnswersAt(way(&["100.64.0.7", "fd7a:115c:a1e0::7"].map(ip), 24800)),
            ),
            (
                "answers_at_ipv4",
                Message::AnswersAt(way(&[ip("100.127.255.1")], 65535)),
            ),
            (
                "taken",
                Message::Taken {
                    cell: Cell::new(3, 1).expect("on the board"),
                    by: ComputerName::from_claim("macpro-xiyo").expect("a name"),
                },
            ),
        ]
    }

    /// The longest name there is, in characters of four bytes each.
    fn longest_pair() -> Message {
        Message::Pair {
            name: ComputerName::from_claim(&"🐇".repeat(ComputerName::MAX_CHARS)).expect("a name"),
            os: Os::Other,
            cell: Cell::new(4, 2).expect("on the board"),
            trust: Trust::Given,
        }
    }

    fn ip(text: &str) -> IpAddr {
        text.parse().expect("a test address")
    }

    fn way(addresses: &[IpAddr], port: u16) -> TailscaleWay {
        TailscaleWay {
            addresses: TailscaleAddresses::from_claim(addresses.iter().copied())
                .expect("Tailscale's"),
            port: PortNumber::new(port).expect("a test port is not 0"),
        }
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
            body_length([0x02, 0x01]),
            Err(WireError::Length(513))
        ));
        assert!(matches!(
            body_length([0xff, 0xff]),
            Err(WireError::Length(65535))
        ));
        assert_eq!(body_length([0x02, 0x00]).expect("512 is the most"), 512);
        assert_eq!(body_length([0x00, 0x01]).expect("1 is the least"), 1);
    }

    #[test]
    fn nobody_makes_this_computer_dial_an_address_that_is_not_of_tailscale() {
        let told = |ipv4, ipv6, port| {
            let way = Wire::AnswersAt(WireWay { ipv4, ipv6, port });
            message(&postcard::to_stdvec(&way).expect("written"))
        };
        let home = Some([192, 168, 0, 7]);
        let theirs = Some([100, 64, 0, 7]);

        assert!(matches!(told(home, None, 24800), Err(WireError::Value(_))));
        assert!(matches!(told(None, None, 24800), Err(WireError::Value(_))));
        assert!(matches!(told(theirs, None, 0), Err(WireError::Value(_))));
        assert_eq!(
            told(theirs, Some([0xfe; 16]), 24800).expect("one of the two is Tailscale's"),
            Message::AnswersAt(way(&[ip("100.64.0.7")], 24800))
        );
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
            dx: 0.0,
            dy: f64::NAN,
        }))
        .expect("written");
        assert!(matches!(message(&scroll), Err(WireError::Value(_))));
    }

    #[test]
    fn a_place_along_an_edge_past_its_ends_or_not_a_number_is_refused() {
        for along in [f64::NAN, f64::INFINITY, -0.01, 1.01] {
            for wire in [
                Wire::Enter {
                    edge: WireEdge::Left,
                    along,
                },
                Wire::ReachedEdge {
                    edge: WireEdge::Right,
                    along,
                },
            ] {
                let body = postcard::to_stdvec(&wire).expect("written");
                assert!(
                    matches!(
                        message(&body),
                        Err(WireError::Value("a place along an edge"))
                    ),
                    "{along}"
                );
            }
        }
    }

    #[test]
    fn a_gesture_outside_its_range_is_refused() {
        let phase = GesturePhase::Changed;
        for step in [
            Gesture::System {
                motion: SystemMotion::Pinch,
                phase,
                progress: f64::NAN,
                velocity: 0.0,
            },
            Gesture::System {
                motion: SystemMotion::Vertical,
                phase,
                progress: 0.25,
                velocity: 101.0,
            },
            Gesture::Magnify { phase, delta: -1.0 },
            Gesture::Rotate {
                phase,
                degrees: f64::INFINITY,
            },
        ] {
            let bytes = frame(&Message::Input(Input::Gesture(step)));
            assert!(matches!(read(&bytes), Err(WireError::Value("a gesture"))));
        }
    }

    #[test]
    fn a_key_the_keyboard_page_does_not_have_is_refused() {
        for key in [0, 0xA5, 0xE8, 0x104] {
            for input in [
                WireInput::Key {
                    key,
                    press: WirePress::Down,
                },
                WireInput::KeyRepeat { key },
            ] {
                let body = postcard::to_stdvec(&Wire::Input(input)).expect("written");

                assert!(
                    matches!(message(&body), Err(WireError::Value("a key"))),
                    "{key:#x}"
                );
            }
        }
    }

    #[test]
    fn a_kind_of_message_nobody_knows_is_refused() {
        // Variant 12 is one past the last of `Wire`.
        assert!(matches!(message(&[12]), Err(WireError::Unreadable(_))));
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
        for (name, sent) in every_message()
            .into_iter()
            .chain([("longest pair", longest_pair())])
        {
            assert!(frame(&sent).len() - HEADER <= MAX_FRAME, "{name}");
        }
    }

    #[test]
    fn the_longest_pairing_comes_back_as_it_was_framed() {
        let sent = longest_pair();

        assert_eq!(read(&frame(&sent)).expect("read"), sent);
    }

    #[test]
    fn a_pairing_without_a_name_is_refused() {
        for name in ["", " ", "\u{7}"] {
            let body = postcard::to_stdvec(&Wire::Pair {
                name,
                os: WireOs::Linux,
                cell: WireCell { column: 3, row: 1 },
                trust: WireTrust::Given,
            })
            .expect("written");

            assert!(
                matches!(message(&body), Err(WireError::Value(_))),
                "{name:?}"
            );
        }
    }

    #[test]
    fn a_taken_cell_off_the_board_or_taken_by_no_name_is_refused() {
        for (cell, by) in [
            (WireCell { column: 5, row: 1 }, "macpro-xiyo"),
            (WireCell { column: 1, row: 3 }, "macpro-xiyo"),
            (WireCell { column: 1, row: 1 }, " "),
        ] {
            let body = postcard::to_stdvec(&Wire::Taken { cell, by }).expect("written");

            assert!(matches!(message(&body), Err(WireError::Value(_))), "{by:?}");
        }
    }

    #[test]
    fn the_longest_taken_fits_a_frame() {
        let sent = Message::Taken {
            cell: Cell::new(4, 2).expect("on the board"),
            by: ComputerName::from_claim(&"🐇".repeat(ComputerName::MAX_CHARS)).expect("a name"),
        };

        assert!(frame(&sent).len() - HEADER <= MAX_FRAME);
        assert_eq!(read(&frame(&sent)).expect("read"), sent);
    }

    #[test]
    fn a_pairing_with_a_cell_off_the_board_is_refused() {
        for (column, row) in [(5, 0), (0, 3), (255, 255)] {
            let body = postcard::to_stdvec(&Wire::Pair {
                name: "Studio Mac",
                os: WireOs::Mac,
                cell: WireCell { column, row },
                trust: WireTrust::Given,
            })
            .expect("written");

            assert!(
                matches!(message(&body), Err(WireError::Value(_))),
                "{column} {row}"
            );
        }
    }

    #[test]
    fn the_stream_tags_are_pinned() {
        assert_eq!([MESSAGES, CLIPBOARDS], [0, 1]);
    }

    /// A clipboard's stream after its tag.
    fn clipboard_stream(copied: &Copied) -> Vec<u8> {
        let (header, body) = clipboard_parts(copied);
        [&header[..], &body].concat()
    }

    #[test]
    fn clipboards_are_pinned_byte_by_byte() {
        for (name, copied) in [
            ("clipboard_hi", Copied::from_text("hi")),
            ("clipboard_hangul", Copied::from_text("한")),
            (
                "clipboard_picture",
                Copied::from_png(png(4, 3)).expect("a PNG"),
            ),
            ("clipboard_too_big", Copied::TooBig { bytes: 1_048_577 }),
        ] {
            insta::assert_snapshot!(name, hex(&clipboard_stream(&copied)));
        }
    }

    #[test]
    fn the_largest_clipboards_round_trip() {
        let mut largest = png(1, 1);
        largest.resize(IMAGE_LIMIT, 7);
        for copied in [
            Copied::from_text(""),
            Copied::from_text("a".repeat(CLIPBOARD_LIMIT)),
            Copied::from_png(largest).expect("a PNG"),
        ] {
            let (header, body) = clipboard_parts(&copied);
            let (kind, length) = clipboard_header(header).expect("a length its kind has");
            assert_eq!(body.len(), length);
            assert_eq!(clipboard(kind, body.to_vec()).expect("valid"), copied);
        }
    }

    #[test]
    fn a_picture_goes_out_and_comes_in_without_being_copied() {
        let bytes = png(4, 3);
        let place = bytes.as_ptr();
        let copied = clipboard(ClipboardKind::Image, bytes).expect("a PNG");
        let Copied::Whole(Contents::Image(image)) = &copied else {
            panic!("a picture came");
        };
        assert_eq!(image.as_png().as_ptr(), place);
        assert_eq!(clipboard_parts(&copied).1.as_ptr(), place);
    }

    #[test]
    fn impossible_clipboard_headers_are_rejected_before_the_body() {
        let header = |kind: u8, length: usize| {
            let [a, b, c, d] = u32::try_from(length).expect("four bytes").to_be_bytes();
            clipboard_header([kind, a, b, c, d])
        };
        for (kind, length) in [
            (0, CLIPBOARD_LIMIT + 1),
            (1, IMAGE_LIMIT + 1),
            (2, 7),
            (2, 9),
            (1, u32::MAX as usize),
        ] {
            assert!(
                matches!(header(kind, length), Err(WireError::Length(_))),
                "{kind} {length}"
            );
        }
        assert!(matches!(header(3, 1), Err(WireError::Value(_))));
    }

    #[test]
    fn invalid_clipboard_bodies_are_rejected() {
        for (kind, body) in [
            (ClipboardKind::Text, vec![0xff]),
            (ClipboardKind::Image, b"GIF89a".to_vec()),
            (ClipboardKind::Image, png(100_000, 100_000)),
            (
                ClipboardKind::TooBig,
                (CLIPBOARD_LIMIT as u64).to_be_bytes().to_vec(),
            ),
            (ClipboardKind::TooBig, vec![1]),
        ] {
            assert!(matches!(clipboard(kind, body), Err(WireError::Value(_))));
        }
    }
}
