//! Whether other computers can use the secure desktop of this PC (#128): the lock screen, the sign-in screen and
//! elevation prompts. Who installs the service says so, and what they leave out stays as it was. It is kept in the
//! command line of the service, which only an administrator changes, and the service starts the core with it.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SecureDesktop {
    #[default]
    Open,
    /// Left to whoever is at the PC.
    Shut,
}

impl SecureDesktop {
    /// Its word on the command line, before `on` or `off`.
    pub const OPTION: &str = "--secure-desktop";
    const OFF: &str = "off";

    /// What a person wrote after the option.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "on" => Some(Self::Open),
            Self::OFF => Some(Self::Shut),
            _ => None,
        }
    }

    /// What the service and its core are started with. Nothing for one that is open, as a service from before there
    /// was a choice has nothing.
    pub fn arguments(self) -> &'static [&'static str] {
        match self {
            Self::Open => &[],
            Self::Shut => &[Self::OPTION, Self::OFF],
        }
    }

    /// What the service with this command line was installed with.
    #[cfg_attr(
        not(any(windows, test)),
        expect(dead_code, reason = "only Windows has the service")
    )]
    pub(crate) fn of_command_line(line: &str) -> Self {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.windows(2).any(|pair| pair == Self::Shut.arguments()) {
            Self::Shut
        } else {
            Self::Open
        }
    }
}

/// What a terminal says of it.
impl fmt::Display for SecureDesktop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let who = match self {
            Self::Open => "other computers can use them",
            Self::Shut => "only whoever is at this one can use them",
        };
        writeln!(
            f,
            "lock screen, sign-in screen and elevation prompts: {who}"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command_line::command_line;

    const PROGRAM: &str = r"C:\Program Files\Burrow\burrow.exe";

    #[test]
    fn what_a_service_was_installed_with_is_read_back_from_its_command_line() {
        for choice in [SecureDesktop::Open, SecureDesktop::Shut] {
            let line = command_line(PROGRAM, &[&["service", "run"], choice.arguments()].concat());
            assert_eq!(SecureDesktop::of_command_line(&line), choice, "{line}");
        }
    }

    #[test]
    fn on_and_off_are_what_a_person_writes() {
        assert_eq!(SecureDesktop::parse("on"), Some(SecureDesktop::Open));
        assert_eq!(SecureDesktop::parse("off"), Some(SecureDesktop::Shut));
        assert_eq!(SecureDesktop::parse("no"), None);
    }
}
