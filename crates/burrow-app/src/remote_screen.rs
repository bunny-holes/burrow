//! The window that shows the screen of another computer (#130): a small core with a loop of its own, beside the desk's.
//!
//! It runs in the process of the window on every system. The account the user signs in with and what that screen shows
//! are the user's alone. On Windows the desk's core runs as the system and talks to the windows over a pipe, and
//! neither of them ever goes there. What this one needs of the desk it is given as `There`: whether that computer is
//! connected, where, and the certificate by which to know it.

mod run;
mod state;
mod update;

use burrow_domain::ScreenSize;

use crate::port::remote_screen::{Event, Host, ScreenInput, SignIn};

pub use run::{Ports, ScreenPresenter, run};
pub use state::{Snapshot, Stage, State, There, Trouble};
pub use update::update;

/// Everything that happens to the window.
#[derive(Clone, PartialEq, Debug)]
pub enum Msg {
    /// What the desk knows of the other computer now. The window sends it with each snapshot it is given.
    Desk(There),
    /// The user said who signs in.
    SignIn(SignIn),
    /// The user did this over the screen.
    PutIn(ScreenInput),
    /// The keyboard types on the screen from now on, or does not any more.
    Typing(bool),
    /// The three keys that every system keeps for itself, so a button sends them.
    CtrlAltDel,
    /// The window has this much room for the screen.
    Room(ScreenSize),
    Screen(Event),
    /// Nothing happened by the moment the state asked to be woken at.
    Woke,
    /// The window is closed.
    Close,
}

/// Everything the window wants done.
#[derive(Clone, PartialEq, Debug)]
pub enum Effect {
    Open {
        host: Host,
        sign_in: SignIn,
        size: ScreenSize,
    },
    PutIn(ScreenInput),
    Resize(ScreenSize),
    Close,
    /// Ask the desk's core for the certificate of the other computer.
    AskDesk,
}

impl From<Event> for Msg {
    fn from(event: Event) -> Self {
        Self::Screen(event)
    }
}
