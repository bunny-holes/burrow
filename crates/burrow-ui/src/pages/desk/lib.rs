//! Pure helpers the desk's views share.

use burrow_domain::Os;
use saseon::IconName;

// The draft draws the four panes for every system but macOS, so Linux and the rest share the Windows glyph.
pub(super) fn os_icon(os: Os) -> IconName {
    match os {
        Os::Mac => IconName::Mac,
        Os::Windows | Os::Linux | Os::Other => IconName::Windows,
    }
}

pub(super) fn os_name(os: Os) -> &'static str {
    match os {
        Os::Mac => "macOS",
        Os::Windows => "Windows",
        Os::Linux => "Linux",
        Os::Other => "another system",
    }
}
