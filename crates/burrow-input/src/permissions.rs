//! Which of the OS's permissions for the mouse and keyboard this process has: what `burrow --check-permissions` says.

use jeopseon::input::{self, Permission};

use crate::convert;

/// The permissions macOS asks the user for before Burrow may capture input and put it in.
const ASKED: [Permission; 2] = [Permission::Accessibility, Permission::InputMonitoring];

/// One line for each permission: its name in System Settings and whether this process has it, and where to allow it
/// when it does not. macOS answers for the process responsible for this one: Burrow when it was opened with `open`,
/// the terminal when it was started from one.
pub fn permissions_report() -> Vec<String> {
    ASKED
        .into_iter()
        .map(|permission| line(permission, input::permitted(permission)))
        .collect()
}

fn line(permission: Permission, on: bool) -> String {
    let name = convert::setting(permission).unwrap_or("A permission");
    if on {
        format!("{name}: on")
    } else {
        format!("{name}: off — {}", convert::where_to_allow(permission))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_permission_on_says_only_so() {
        assert_eq!(line(Permission::Accessibility, true), "Accessibility: on");
    }

    #[test]
    fn a_permission_off_says_where_to_allow_it() {
        assert_eq!(
            line(Permission::InputMonitoring, false),
            "Input Monitoring: off — allow Burrow in System Settings › Privacy & Security › Input Monitoring"
        );
    }
}
