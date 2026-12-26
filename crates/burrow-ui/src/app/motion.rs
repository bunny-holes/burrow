//! Reduced motion, which saseon reads from the system and follows.

use saseon::{App, Context, Window};

/// Keeps GPUI's reduced motion with the system's. Called once, after `saseon::init`.
pub(crate) fn follow_the_system(cx: &mut App) {
    // A test sets reduced motion itself: the developer's own setting would change what it sees.
    if cfg!(not(test)) {
        saseon::motion::follow_system_reduce_motion(cx);
    }
}

/// Windows tells saseon of no change. The setting is changed in another app, so it is read again when this window comes
/// back to the front.
pub(crate) fn read_again_on_return<V: 'static>(window: &mut Window, cx: &mut Context<V>) {
    if cfg!(windows) {
        cx.observe_window_activation(window, |_, window, cx| {
            if window.is_window_active() {
                saseon::base::apply_system_reduce_motion(cx);
            }
        })
        .detach();
    }
}
