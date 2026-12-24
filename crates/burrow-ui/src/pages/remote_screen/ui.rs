//! The window's views and its screen.

mod remote_screen;
mod sign_in_view;
mod strip_view;
mod told;

pub(crate) use remote_screen::RemoteScreen;
pub(crate) use sign_in_view::SignInState;
#[cfg(debug_assertions)]
pub(crate) use sign_in_view::{SignInActions, SignInView};
pub(crate) use strip_view::StripState;
#[cfg(debug_assertions)]
pub(crate) use strip_view::{StripActions, StripView};
#[cfg(debug_assertions)]
pub(crate) use told::told;
