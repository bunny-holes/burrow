//! OS notifications, for when the window is not active.

use burrow_domain::Notice;

pub trait Notifier: Send {
    fn notify(&mut self, notice: &Notice);
}
