/// What the OS lets Burrow do. Posting input needs Accessibility; watching for the way back
/// needs Input Monitoring as well. Neither permission replaces a working capture and emulator.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputStatus {
    #[default]
    Checking,
    Allowed,
    MissingAccessibility,
    MissingInputMonitoring,
    MissingBoth,
    /// The OS grants access, but the input mechanisms or the screen are unavailable.
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputPermission {
    Accessibility,
    InputMonitoring,
}

impl InputStatus {
    pub fn from_permissions(accessibility: bool, monitoring: bool) -> Self {
        match (accessibility, monitoring) {
            (true, true) => Self::Allowed,
            (false, true) => Self::MissingAccessibility,
            (true, false) => Self::MissingInputMonitoring,
            (false, false) => Self::MissingBoth,
        }
    }

    pub fn missing(self, permission: InputPermission) -> bool {
        matches!(
            (self, permission),
            (Self::MissingBoth, _)
                | (Self::MissingAccessibility, InputPermission::Accessibility)
                | (
                    Self::MissingInputMonitoring,
                    InputPermission::InputMonitoring
                )
        )
    }

    pub fn controllable(self) -> bool {
        self == Self::Allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_working_way_in_and_back_allows_control() {
        for accessibility in [false, true] {
            for monitoring in [false, true] {
                let status = InputStatus::from_permissions(accessibility, monitoring);
                assert_eq!(
                    status.missing(InputPermission::Accessibility),
                    !accessibility
                );
                assert_eq!(
                    status.missing(InputPermission::InputMonitoring),
                    !monitoring
                );
                assert_eq!(status.controllable(), accessibility && monitoring);
            }
        }
        assert!(!InputStatus::default().controllable());
        assert!(!InputStatus::Unavailable.controllable());
    }
}
