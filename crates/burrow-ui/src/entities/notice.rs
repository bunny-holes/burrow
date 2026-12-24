//! Whom a notice is about, as the window and the OS both say it.

use burrow_domain::Notice;

/// The computer's name, or how many there are when several did the same at once.
pub(crate) fn who(notice: &Notice) -> String {
    match notice.others {
        0 => notice.computer.name.to_string(),
        others => format!("{} computers", others + 1),
    }
}
