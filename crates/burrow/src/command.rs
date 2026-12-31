//! What the command line asks for.

use burrow_app::Sharing;
use burrow_service::firewall::{Networks, Senders};
use burrow_service::{Asked, SecureDesktop};

/// What `burrow` was started to do.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Command {
    /// The desk window. On Windows the core runs in the service, and this is the window alone.
    Desk(Sharing),
    /// The app's stories with no core behind them.
    #[cfg(debug_assertions)]
    Library,
    /// Burrow's Windows service.
    Service(Service),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Service {
    /// Puts the service on this computer, replacing Burrow 1.x, and starts it, as the person said.
    Install(Asked),
    /// Stops the service and takes it off.
    Uninstall,
    /// Says how the service is.
    Status,
    /// The service itself, as the Service Control Manager starts it.
    Run(SecureDesktop),
    /// Burrow's core, as the service starts it in the session on the screen.
    Core(SecureDesktop, Sharing),
    /// The replacement waits for the old service to stop, then starts the updated service.
    ResumeUpdate(Sharing),
}

/// The arguments the Service Control Manager starts the service with, before those of its `SecureDesktop`.
#[cfg_attr(
    not(any(windows, test)),
    expect(dead_code, reason = "only Windows has the service")
)]
pub(crate) const RUN: &[&str] = &["service", "run"];
/// The arguments the service starts the core with, before those of its `SecureDesktop`.
#[cfg_attr(
    not(any(windows, test)),
    expect(dead_code, reason = "only Windows has the service")
)]
pub(crate) const CORE: &[&str] = &["service", "core"];

fn sharing_on_restart<'a>(words: &'a [&'a str]) -> (&'a [&'a str], Sharing) {
    match words {
        [options @ .., burrow_service::SHARING_STOPPED] => (options, Sharing::Stopped),
        _ => (words, Sharing::On),
    }
}

/// What the arguments after the program's name ask for; `None` when they are not understood.
pub(crate) fn parse<S: AsRef<str>>(arguments: &[S]) -> Option<Command> {
    let words: Vec<&str> = arguments.iter().map(AsRef::as_ref).collect();
    match words.as_slice() {
        [] => Some(Command::Desk(Sharing::On)),
        #[cfg(not(windows))]
        ["--sharing-stopped"] => Some(Command::Desk(Sharing::Stopped)),
        // An older macOS gives an app opened from Finder its process serial number.
        [serial] if serial.starts_with("-psn_") => Some(Command::Desk(Sharing::On)),
        #[cfg(debug_assertions)]
        ["--library"] => Some(Command::Library),
        ["service", "install", options @ ..] => install(options),
        ["service", "uninstall"] => Some(Command::Service(Service::Uninstall)),
        ["service", "status"] => Some(Command::Service(Service::Status)),
        ["service", "run", rest @ ..] => {
            secure_desktop(rest).map(|it| Command::Service(Service::Run(it)))
        }
        ["service", "core", rest @ ..] => {
            let (rest, sharing) = sharing_on_restart(rest);
            secure_desktop(rest).map(|it| Command::Service(Service::Core(it, sharing)))
        }
        ["service", "resume-update", rest @ ..] => {
            let (rest, sharing) = sharing_on_restart(rest);
            rest.is_empty()
                .then_some(Command::Service(Service::ResumeUpdate(sharing)))
        }
        _ => None,
    }
}

/// What the service or its core was started with, after what makes it that.
fn secure_desktop(rest: &[&str]) -> Option<SecureDesktop> {
    match rest {
        [] => Some(SecureDesktop::Open),
        [SecureDesktop::OPTION, value] => SecureDesktop::parse(value),
        _ => None,
    }
}

fn install(options: &[&str]) -> Option<Command> {
    let mut asked = Asked::default();
    let mut options = options.iter();
    while let Some(&option) = options.next() {
        let value = *options.next()?;
        match (option, value) {
            ("--networks", "private") => asked.allowed.networks = Some(Networks::PRIVATE),
            ("--networks", "all") => asked.allowed.networks = Some(Networks::ALL),
            ("--allow-from", addresses) => asked.allowed.from = Some(Senders::parse(addresses)?),
            (SecureDesktop::OPTION, value) => {
                asked.secure_desktop = Some(SecureDesktop::parse(value)?);
            }
            _ => return None,
        }
    }
    Some(Command::Service(Service::Install(asked)))
}

#[cfg(test)]
mod tests {
    use burrow_service::firewall::Choice;

    use super::*;

    #[test]
    fn no_arguments_open_the_desk() {
        assert_eq!(parse::<&str>(&[]), Some(Command::Desk(Sharing::On)));
        assert_eq!(parse(&["-psn_0_12345"]), Some(Command::Desk(Sharing::On)));
    }

    #[test]
    fn the_service_is_installed_removed_and_asked_about() {
        assert_eq!(
            parse(&["service", "install"]),
            Some(Command::Service(Service::Install(Asked::default())))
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
            Some(Command::Service(Service::Install(Asked {
                allowed: Choice { networks, from },
                secure_desktop: None,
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
            &["--secure-desktop", "no"],
        ] {
            assert_eq!(installing(wrong), None, "{wrong:?}");
        }
    }

    #[test]
    fn installing_takes_whether_other_computers_can_use_the_lock_screen() {
        for (said, choice) in [("on", SecureDesktop::Open), ("off", SecureDesktop::Shut)] {
            assert_eq!(
                parse(&["service", "install", "--secure-desktop", said]),
                Some(Command::Service(Service::Install(Asked {
                    secure_desktop: Some(choice),
                    ..Asked::default()
                })))
            );
        }
    }

    #[test]
    fn the_service_and_its_core_start_with_the_arguments_they_are_given() {
        for choice in [SecureDesktop::Open, SecureDesktop::Shut] {
            let started = |with: &[&'static str]| parse(&[with, choice.arguments()].concat());
            assert_eq!(started(RUN), Some(Command::Service(Service::Run(choice))));
            assert_eq!(
                started(CORE),
                Some(Command::Service(Service::Core(choice, Sharing::On)))
            );
        }
        assert_eq!(parse(&["service", "core", "--secure-desktop"]), None);
        assert_eq!(
            parse(&[
                "service",
                "core",
                "--secure-desktop",
                "off",
                "--sharing-stopped"
            ]),
            Some(Command::Service(Service::Core(
                SecureDesktop::Shut,
                Sharing::Stopped
            )))
        );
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
