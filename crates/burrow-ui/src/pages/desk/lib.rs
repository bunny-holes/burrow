//! Pure helpers the desk's views share.

use burrow_domain::Os;

pub(super) fn os_name(os: Os) -> &'static str {
    match os {
        Os::Mac => "macOS",
        Os::Windows => "Windows",
        Os::Linux => "Linux",
        Os::Other => "another system",
    }
}
