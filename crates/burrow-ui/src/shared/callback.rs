//! What a view is handed to call when something happens to it.

use saseon::{App, Window};

/// A handler a view calls with what happened, the window and the app: a `Box` so a view's struct can hold one.
pub(crate) type Callback<Event> = Box<dyn Fn(&Event, &mut Window, &mut App)>;
