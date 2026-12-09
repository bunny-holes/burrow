//! The shape of what a View reports its input through.

use gpui::{App, Window};

/// What a View calls when its input happens: the event, then the window and the app it happened in.
pub(crate) type Callback<Event> = Box<dyn Fn(&Event, &mut Window, &mut App)>;
