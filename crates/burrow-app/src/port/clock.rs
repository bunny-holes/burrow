//! The time, read once for every message.

use burrow_domain::Timestamp;

pub trait Clock: Send {
    /// Now, on a clock that never goes back.
    fn now(&self) -> Timestamp;
}
