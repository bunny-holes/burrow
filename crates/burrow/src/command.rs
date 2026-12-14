//! What the command line asks for.

/// What `burrow` was started to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Command {
    /// The desk window. On Windows the core runs in the service, and this is the window alone.
    Desk,
    /// The app's stories with no core behind them.
    #[cfg(debug_assertions)]
    Library,
    /// Burrow's Windows service.
    Service(Service),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Service {
    /// Puts the service on this computer, replacing Burrow 1.x, and starts it.
    Install,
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

pub(crate) const USAGE: &str = "\
usage: burrow                      open the desk
       burrow service install      put Burrow's service on this computer and start it (as administrator)
       burrow service uninstall    stop the service and take it off (as administrator)
       burrow service status       say how the service is";

/// What the arguments after the program's name ask for; `None` when they are not understood.
pub(crate) fn parse<S: AsRef<str>>(arguments: &[S]) -> Option<Command> {
    let words: Vec<&str> = arguments.iter().map(AsRef::as_ref).collect();
    match words.as_slice() {
        [] => Some(Command::Desk),
        #[cfg(debug_assertions)]
        ["--library"] => Some(Command::Library),
        ["service", "install"] => Some(Command::Service(Service::Install)),
        ["service", "uninstall"] => Some(Command::Service(Service::Uninstall)),
        ["service", "status"] => Some(Command::Service(Service::Status)),
        ["service", "run"] => Some(Command::Service(Service::Run)),
        ["service", "core"] => Some(Command::Service(Service::Core)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_arguments_open_the_desk() {
        assert_eq!(parse::<&str>(&[]), Some(Command::Desk));
    }

    #[test]
    fn the_service_is_installed_removed_and_asked_about() {
        assert_eq!(
            parse(&["service", "install"]),
            Some(Command::Service(Service::Install))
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
