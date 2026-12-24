//! The screen of another computer, shown in a window here. Whether a computer takes such connections, and turning that
//! on, is `remote_desktop`'s.
//!
//! One screen at a time. It is open from `open` until `Ended`, which comes once, whatever ended it.

use std::fmt;
use std::net::SocketAddr;
use std::sync::Arc;

use burrow_domain::{Button, CertificateDigest, KeyCode, Press, ScreenSize};

use super::Sink;

/// The computer to connect to, and how to know that it is the one the user chose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Host {
    pub address: SocketAddr,
    /// What its Remote Desktop shows, as its own Burrow said over the paired connection. The user's name and password
    /// go only to a computer that shows this certificate and has its key.
    pub certificate: CertificateDigest,
}

/// The account on the other computer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SignIn {
    pub user: String,
    pub password: Password,
}

/// A password on its way from the window to the other computer. It is never written: not to a file, a log, a debug line
/// or the core of another process.
#[derive(Clone, PartialEq, Eq)]
pub struct Password(String);

impl Password {
    pub fn new(password: String) -> Self {
        Self(password)
    }

    /// For the one place that proves it to the other computer.
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Password {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Password")
    }
}

/// Its memory does not go back with the password in it.
impl Drop for Password {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.0).into_bytes();
        bytes.fill(0);
        // So that the compiler does not leave out a write nobody reads.
        std::hint::black_box(&bytes);
    }
}

/// The whole screen at one moment. Two pictures share the tiles that did not change between them.
#[derive(Clone, PartialEq, Debug)]
pub struct Picture {
    pub width: u16,
    pub height: u16,
    /// They cover the picture and do not overlap. Their number and places stay while the size does.
    pub tiles: Arc<[Arc<Tile>]>,
}

/// A part of a picture.
#[derive(PartialEq, Eq)]
pub struct Tile {
    pub left: u16,
    pub top: u16,
    pub width: u16,
    pub height: u16,
    /// Blue, green, red and an opaque alpha for each pixel, row after row.
    pub pixels: Vec<u8>,
}

/// Its place, without the pixels: they are somebody's screen.
impl fmt::Debug for Tile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Tile({}×{} at {}, {})",
            self.width, self.height, self.left, self.top
        )
    }
}

/// What the pointer looks like over the screen, as the other computer draws it.
#[derive(Clone, PartialEq, Debug)]
pub enum Pointer {
    /// The system's plain arrow.
    Arrow,
    Hidden,
    Drawn(Arc<PointerShape>),
}

#[derive(PartialEq, Eq, Debug)]
pub struct PointerShape {
    pub width: u16,
    pub height: u16,
    /// The pixel that points, from the left and the top.
    pub tip: (u16, u16),
    /// Blue, green, red and alpha for each pixel, row after row. The colours are not multiplied by the alpha.
    pub pixels: Vec<u8>,
}

/// What the user did over the screen, for the other computer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScreenInput {
    /// The pointer is on this pixel of the screen.
    Point {
        x: u16,
        y: u16,
    },
    Button {
        button: Button,
        press: Press,
    },
    /// In the 120ths of a notch Windows uses, positive to the right and away from the user.
    Wheel {
        dx: i32,
        dy: i32,
    },
    Key {
        key: KeyCode,
        press: Press,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    /// The other computer took the name and password, and its screen comes next.
    SignedIn,
    /// The screen changed. This is all of it, so an older picture can be left out.
    Shows(Picture),
    Points(Pointer),
    /// It is over, and nothing comes after this.
    Ended(End),
}

/// Why a screen is not open any more, or never was.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum End {
    /// `close` was called.
    Closed,
    /// Nothing answered at the address.
    NoAnswer,
    /// What answered shows another certificate than the computer the user chose, or cannot prove that it has its key. It
    /// was told neither the name nor the password.
    AnotherComputer,
    /// The name or the password is wrong.
    WrongSignIn,
    /// The account exists, but may not come in this way: it is no Remote Desktop user, has no password, is locked or has
    /// to change its password first.
    NotAllowed,
    /// The other computer ended it: somebody signed out there or took the session over.
    EndedThere,
    /// The connection broke, or something else failed, for the log and the window.
    Failed(String),
}

pub trait RemoteScreen: Send {
    /// Connects to `host`, signs in and shows its screen at `size`, or at the nearest it has. Returns at once. A screen
    /// that is open is closed first, and its `Ended` comes before anything of this one.
    fn open(&mut self, host: Host, sign_in: SignIn, size: ScreenSize, sink: Sink<Event>);

    /// Puts `input` in there. What is put in arrives in order; the pointer may skip places it went through. Dropped when
    /// no screen is open or it is not signed in yet.
    fn put_in(&mut self, input: ScreenInput);

    /// Asks for the screen at another size, as when the window here changes. A computer that cannot goes on as it is.
    fn resize(&mut self, size: ScreenSize);

    /// Lets go of the screen. What runs there goes on. Does nothing when none is open.
    fn close(&mut self);
}
