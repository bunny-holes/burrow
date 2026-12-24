//! The window with the screen of another computer (#130): who signs in, then what that computer shows, with the
//! keyboard and mouse going there while it has the focus.

mod api;
mod lib;
mod model;
mod ui;

pub(crate) use ui::RemoteScreen;
// For the Library, which draws the window's parts in every state they can be in.
#[cfg(debug_assertions)]
pub(crate) use ui::{
    SignInActions, SignInState, SignInView, StripActions, StripState, StripView, told,
};
