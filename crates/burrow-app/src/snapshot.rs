use burrow_domain::{Computer, Notice, OnShelf, Placed};

use crate::port::discovery;

/// What the screen shows, as plain values. Handed over only when it changed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Snapshot {
    pub this_computer: Computer,
    /// The computers on the desk, this computer among them.
    pub desk: Vec<Placed>,
    /// The computers heard nearby, in the order they were first heard, and what the user made of each.
    pub shelf: Vec<OnShelf>,
    /// The last notice for the window, if any. The window decides how long it stays.
    pub notice: Option<WindowNotice>,
    pub discovery: DiscoveryStatus,
}

/// A notice for the window, numbered so that the same news again starts it over.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WindowNotice {
    pub number: u64,
    pub notice: Notice,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DiscoveryStatus {
    Off,
    Looking,
    /// It stopped and says why, so a blocked permission is shown rather than an empty shelf.
    Failed(discovery::Error),
}
