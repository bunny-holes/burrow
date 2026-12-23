//! What Windows's settings come to, as plain values: built and tested on every OS.

use burrow_domain::RemoteDesktopStatus;

/// What decides whether this computer takes Remote Desktop connections.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Settings {
    /// `EditionID`, such as `Professional` or `Core`.
    pub(crate) edition: String,
    /// What an administrator's policy says of denying connections, when one is set. It stands over `denied`.
    pub(crate) denied_by_policy: Option<bool>,
    /// The setting itself.
    pub(crate) denied: bool,
    /// Whether the firewall lets the connections in on the networks this computer is on now.
    pub(crate) firewall_open: bool,
}

impl Settings {
    pub(crate) fn status(&self) -> RemoteDesktopStatus {
        // Every Home edition is `Core` something: `CoreN`, `CoreSingleLanguage`, `CoreCountrySpecific`.
        if self.edition.starts_with("Core") {
            return RemoteDesktopStatus::NoHost;
        }
        match (self.denied_by_policy, self.denied) {
            (Some(true), _) => RemoteDesktopStatus::HeldOff,
            (Some(false), _) | (None, false) if self.firewall_open => RemoteDesktopStatus::On,
            _ => RemoteDesktopStatus::Off,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on() -> Settings {
        Settings {
            edition: "Professional".to_owned(),
            denied_by_policy: None,
            denied: false,
            firewall_open: true,
        }
    }

    #[test]
    fn it_is_on_when_allowed_and_let_through_the_firewall() {
        assert_eq!(on().status(), RemoteDesktopStatus::On);
    }

    #[test]
    fn it_is_off_when_denied_or_kept_out_by_the_firewall() {
        let denied = Settings {
            denied: true,
            ..on()
        };
        let kept_out = Settings {
            firewall_open: false,
            ..on()
        };

        assert_eq!(denied.status(), RemoteDesktopStatus::Off);
        assert_eq!(kept_out.status(), RemoteDesktopStatus::Off);
    }

    #[test]
    fn a_policy_stands_over_the_setting() {
        let held_off = Settings {
            denied_by_policy: Some(true),
            ..on()
        };
        let allowed = Settings {
            denied_by_policy: Some(false),
            denied: true,
            ..on()
        };
        let allowed_but_kept_out = Settings {
            firewall_open: false,
            ..allowed.clone()
        };

        assert_eq!(held_off.status(), RemoteDesktopStatus::HeldOff);
        assert_eq!(allowed.status(), RemoteDesktopStatus::On);
        assert_eq!(allowed_but_kept_out.status(), RemoteDesktopStatus::Off);
    }

    #[test]
    fn home_editions_take_no_connections_whatever_is_set() {
        for edition in ["Core", "CoreN", "CoreSingleLanguage", "CoreCountrySpecific"] {
            let home = Settings {
                edition: edition.to_owned(),
                ..on()
            };

            assert_eq!(home.status(), RemoteDesktopStatus::NoHost, "{edition}");
        }
    }
}
