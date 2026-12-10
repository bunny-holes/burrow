use burrow_domain::{ComputerId, Nearby, WindowFocus};

use crate::port::discovery;

/// Everything that happens to the app.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Msg {
    /// The loop began. `run` sends it first, itself.
    Started,
    NearbyHeard(Nearby),
    NearbyGone(ComputerId),
    DiscoveryFailed(discovery::Error),
    /// The window gained or lost the OS focus.
    WindowFocus(WindowFocus),
    /// The user set a computer on the shelf aside.
    Ignore(ComputerId),
    /// The user took back ignoring a computer.
    Restore(ComputerId),
    Quit,
}

impl From<discovery::Event> for Msg {
    fn from(event: discovery::Event) -> Self {
        match event {
            discovery::Event::Heard(nearby) => Self::NearbyHeard(nearby),
            discovery::Event::Gone(id) => Self::NearbyGone(id),
        }
    }
}
