//! What the command line asks for.

use burrow_service::firewall::{Choice, Networks, Senders};

/// What `burrow` was started to do.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Command {
    /// The desk window. On Windows the core runs in the service, and this is the window alone.
    Desk,
    /// The app's stories with no core behind them.
    #[cfg(debug_assertions)]
    Library,
    /// Burrow's Windows service.
    Service(Service),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Service {
    /// Puts the service on this computer, replacing Burrow 1.x, and starts it. The firewall lets in whom the choice says.
    Install(Choice),
    /// Stops the service and takes it off.
    Uninstall,
    /// Says how the service is.
    Status,
    /// The service itself, as the Service Control Manager starts it.
    Run,
    /// Burrow's core, as the service starts it in the session on the screen.
    Core,
}

/// The arguments the Service Control Manager starts the service with.
#[cfg_attr(
    not(any(windows, test)),
    expect(dead_code, reason = "only Windows has the service")
)]
pub(crate) const RUN: &[&str] = &["service", "run"];
/// The arguments the service starts the core with.
#[cfg_attr(
    not(any(windows, test)),
    expect(dead_code, reason = "only Windows has the service")
)]
pub(crate) const CORE: &[&str] = &["service", "core"];

/// What the arguments after the program's name ask for; `None` when they are not understood.
pub(crate) fn parse<S: AsRef<str>>(arguments: &[S]) -> Option<Command> {
    let words: Vec<&str> = arguments.iter().map(AsRef::as_ref).collect();
    match words.as_slice() {
        [] => Some(Command::Desk),
        // An older macOS gives an app opened from Finder its process serial number.
        [serial] if serial.starts_with("-psn_") => Some(Command::Desk),
        #[cfg(debug_assertions)]
        ["--library"] => Some(Command::Library),
        ["service", "install", options @ ..] => install(options),
        ["service", "uninstall"] => Some(Command::Service(Service::Uninstall)),
        ["service", "status"] => Some(Command::Service(Service::Status)),
        ["service", "run"] => Some(Command::Service(Service::Run)),
        ["service", "core"] => Some(Command::Service(Service::Core)),
        _ => None,
    }
}

fn install(options: &[&str]) -> Option<Command> {
    let mut allowed = Choice::default();
    let mut options = options.iter();
    while let Some(&option) = options.next() {
        let value = *options.next()?;
        match (option, value) {
            ("--networks", "private") => allowed.networks = Some(Networks::PRIVATE),
            ("--networks", "all") => allowed.networks = Some(Networks::ALL),
            ("--allow-from", addresses) => allowed.from = Some(Senders::parse(addresses)?),
            _ => return None,
        }
    }
    Some(Command::Service(Service::Install(allowed)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_arguments_open_the_desk() {
        assert_eq!(parse::<&str>(&[]), Some(Command::Desk));
        assert_eq!(parse(&["-psn_0_12345"]), Some(Command::Desk));
    }

    #[test]
    fn the_service_is_installed_removed_and_asked_about() {
        assert_eq!(
            parse(&["service", "install"]),
            Some(Command::Service(Service::Install(Choice::default())))
        );
        assert_eq!(
            parse(&["service", "uninstall"]),
            Some(Command::Service(Service::Uninstall))
        );
        assert_eq!(
            parse(&["service", "status"]),
            Some(Command::Service(Service::Status))
        );
    }

    #[test]
    fn installing_takes_whom_the_firewall_lets_in() {
        let installing = |options: &[&str]| parse(&[&["service", "install"], options].concat());
        let allowed = |networks, from: Option<&str>| {
            let from = from.map(|from| Senders::parse(from).expect("test addresses are ones"));
            Some(Command::Service(Service::Install(Choice {
                networks,
                from,
            })))
        };

        assert_eq!(
            installing(&["--networks", "all"]),
            allowed(Some(Networks::ALL), None)
        );
        assert_eq!(
            installing(&["--allow-from", "192.168.0.0/24", "--networks", "private"]),
            allowed(Some(Networks::PRIVATE), Some("192.168.0.0/24"))
        );
        for wrong in [
            &["--networks"][..],
            &["--networks", "public"],
            &["--allow-from", "studio"],
            &["--everybody", "yes"],
        ] {
            assert_eq!(installing(wrong), None, "{wrong:?}");
        }
    }

    #[test]
    fn the_service_and_its_core_start_with_the_arguments_they_are_given() {
        assert_eq!(parse(RUN), Some(Command::Service(Service::Run)));
        assert_eq!(parse(CORE), Some(Command::Service(Service::Core)));
    }

    #[cfg(debug_assertions)]
    #[test]
    fn the_library_opens_in_a_debug_build() {
        assert_eq!(parse(&["--library"]), Some(Command::Library));
    }

    #[test]
    fn anything_else_is_not_understood() {
        assert_eq!(parse(&["service"]), None);
        assert_eq!(parse(&["service", "start"]), None);
        assert_eq!(parse(&["--help"]), None);
        assert_eq!(parse(&["service", "install", "now"]), None);
    }
}
