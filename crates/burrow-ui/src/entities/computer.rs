//! How a computer looks wherever it is shown.

use burrow_domain::Os;
use saseon::IconName;

// The draft draws the four panes for every system but macOS, so Linux and the rest share the Windows glyph.
pub(crate) fn os_icon(os: Os) -> IconName {
    match os {
        Os::Mac => IconName::Mac,
        Os::Windows | Os::Linux | Os::Other => IconName::Windows,
    }
}
