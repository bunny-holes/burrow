//! The rules of a shared desk: computers, the desk, the shelf and notices. No I/O, no clock, no runtime: time and ids
//! are arguments, so every rule is a plain function a test can call.

#![forbid(unsafe_code)]

mod access;
mod clipboard;
mod computer;
mod desk;
mod fingerprint;
mod gesture;
mod input;
mod key;
mod mark;
mod network;
mod notice;
mod pairing;
mod place;
mod places;
mod port_number;
mod remote_desktop;
mod remote_screen;
mod return_home;
mod shelf;
mod tailscale;
mod time;

pub use access::{InputPermission, InputStatus};
pub use clipboard::{
    CLIPBOARD_LIMIT, ClipboardImage, ClipboardText, Contents, Copied, IMAGE_LIMIT, ImageRefused,
    PIXEL_LIMIT, TooBig, check_pixels,
};
pub use computer::{Computer, ComputerId, ComputerName, Nearby, Os};
pub use desk::{Arranger, Cell, DESK_COLUMNS, DESK_ROWS, Desk, Followed, Join, Placed, Toward};
pub use fingerprint::Fingerprint;
pub use gesture::{Gesture, GesturePhase, OpenGesture, SystemMotion};
pub use input::{Along, Button, Edge, Input, KeyCode, Press};
pub use key::{ComputerKey, KeyError};
pub use mark::Mark;
pub use network::NetworkId;
pub use notice::{
    Delivery, Notice, NoticeKind, PAIRING_ASK_PAUSE, STARTUP_QUIET, WindowFocus, is_startup_burst,
};
pub use pairing::{PAIRING_PATIENCE, PAIRING_TRIES, PairingCode};
pub use place::{Place, PlaceId, PlaceName};
pub use places::{KeptPlace, KeptPlaces, KeptWay, Places, Whereabouts};
pub use port_number::{PortNumber, PortRange};
pub use remote_desktop::RemoteDesktopStatus;
pub use remote_screen::{CertificateDigest, ScreenSize};
pub use return_home::ReturnHome;
pub use shelf::{Heard, OnShelf, SHELF_CAPACITY, Shelf, Standing};
pub use tailscale::{Tailscale, TailscaleAddresses, TailscaleWay, is_of_tailscale};
pub use time::Timestamp;
