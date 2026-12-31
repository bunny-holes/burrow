//! Putting the service on this computer and taking it off, as an administrator; and how it is, for anyone.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows::Win32::System::ApplicationInstallationAndServicing::MsiEnumRelatedProductsW;
use windows::Win32::System::RemoteDesktop::WTSGetActiveConsoleSessionId;
use windows::core::{PWSTR, w};
use windows_service::service::{
    Service, ServiceAccess, ServiceAction, ServiceActionType, ServiceErrorControl,
    ServiceFailureActions, ServiceFailureResetPeriod, ServiceInfo, ServiceStartType, ServiceState,
    ServiceType,
};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

use super::firewall::Rules;
use super::{Error, NAME, programs, search_path};
use crate::command_line::runs;
use crate::firewall::{Choice, Firewall};
use crate::supervisor::SessionId;
use crate::{Asked, SecureDesktop};

/// What the Services window says of it.
fn description(secure_desktop: SecureDesktop) -> &'static str {
    match secure_desktop {
        SecureDesktop::Open => {
            "Keeps Burrow's core on this computer's own screen, the lock screen, the sign-in screen and elevation prompts included."
        }
        SecureDesktop::Shut => {
            "Keeps Burrow's core on this computer's own screen, but for the lock screen, the sign-in screen and elevation prompts."
        }
    }
}

/// The name of its rule in the firewall.
const FIREWALL_RULE: &str = "Burrow";

/// How long a service that is told to stop, or deleted, may take.
const SERVICE_PATIENCE: Duration = Duration::from_secs(30);
const LOOK_AGAIN: Duration = Duration::from_millis(250);

/// Windows' own error numbers the install expects.
const ACCESS_DENIED: i32 = 5;
const SERVICE_DOES_NOT_EXIST: i32 = 1060;
const SERVICE_NOT_ACTIVE: i32 = 1062;
const SERVICE_MARKED_FOR_DELETE: i32 = 1072;
/// msiexec's exit codes that mean the product is gone: removed, removed until a restart, or never there.
const MSI_REMOVED: [i32; 3] = [0, 3010, 1605];

/// What installing left on this computer.
pub struct Installed {
    pub program: PathBuf,
    pub firewall: Firewall,
    pub secure_desktop: SecureDesktop,
}

/// Installs the service from `from`, this program, run with `arguments`, and starts it. Burrow 1.x and a service named
/// Burrow that is not this one go first. The firewall lets in whom `asked` says, on the ports of `listens`.
pub fn install(
    from: &Path,
    arguments: &[&str],
    listens: &RangeInclusive<u16>,
    asked: Asked,
) -> Result<Installed, Error> {
    let manager = manager(ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE)?;
    let secure_desktop = match asked.secure_desktop {
        Some(said) => said,
        None => secure_desktop_there(&manager, NAME)?,
    };
    remove_burrow_1()?;
    make_way(&manager)?;
    let program = programs::place(from)?;
    let found = programs::folder().and_then(|folder| {
        search_path::add(&folder.to_string_lossy())
            .map_err(|error| Error::failed("the system's Path could not be changed", error))
    });
    if let Err(error) = found {
        tracing::warn!(%error, "terminals do not find burrow by its name");
    }
    let firewall = allow_through_firewall(&program, listens, asked.allowed)?;
    let arguments = [arguments, secure_desktop.arguments()].concat();
    let service = register(&manager, NAME, &program, &arguments)?;
    service
        .set_description(description(secure_desktop))
        .map_err(|error| Error::failed("the service's description could not be set", error))?;
    restart_on_failure(&service)?;
    service
        .start::<&OsStr>(&[])
        .map_err(|error| Error::failed("the service could not start", error))?;
    Ok(Installed {
        program,
        firewall,
        secure_desktop,
    })
}

/// Stops the service there, so that its program can be replaced. One that runs another program is not Burrow's, and goes.
fn make_way(manager: &ServiceManager) -> Result<(), Error> {
    let access = ServiceAccess::QUERY_CONFIG | ServiceAccess::QUERY_STATUS | ServiceAccess::STOP;
    let Some(service) = find(manager, NAME, access)? else {
        return Ok(());
    };
    let is_ours = runs(
        &command_of(&service)?,
        &programs::program()?.to_string_lossy(),
    );
    if is_ours {
        return stop(&service);
    }
    drop(service);
    remove_service(manager)?;
    tracing::info!("another service named {NAME} is removed");
    Ok(())
}

/// Makes the service, or makes the one there this one. That is changed and never deleted: what it was installed with stays
/// in it when an installation ends half way, and Windows deletes no service that somebody holds open.
fn register(
    manager: &ServiceManager,
    name: &str,
    program: &Path,
    arguments: &[&str],
) -> Result<Service, Error> {
    let service = ServiceInfo {
        name: name.into(),
        display_name: name.into(),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: program.into(),
        launch_arguments: arguments.iter().map(OsString::from).collect(),
        dependencies: Vec::new(),
        // LocalSystem, as every service of Burrow's was made.
        account_name: None,
        account_password: None,
    };
    let access = ServiceAccess::CHANGE_CONFIG | ServiceAccess::START | ServiceAccess::QUERY_STATUS;
    match find(manager, name, access)? {
        Some(there) => there.change_config(&service).map(|()| there),
        None => manager.create_service(&service, access),
    }
    .map_err(|error| refused("the service could not be made", &error))
}

/// The service with this name; none when there is none.
fn find(
    manager: &ServiceManager,
    name: &str,
    access: ServiceAccess,
) -> Result<Option<Service>, Error> {
    match manager.open_service(name, access) {
        Ok(service) => Ok(Some(service)),
        Err(error) if os_error(&error) == Some(SERVICE_DOES_NOT_EXIST) => Ok(None),
        Err(error) => Err(refused("the service could not be opened", &error)),
    }
}

/// What the service there was installed with, or a new one has. One that cannot be read stops the installation: it may
/// have shut other computers out.
fn secure_desktop_there(manager: &ServiceManager, name: &str) -> Result<SecureDesktop, Error> {
    match find(manager, name, ServiceAccess::QUERY_CONFIG)? {
        Some(service) => Ok(SecureDesktop::of_command_line(&command_of(&service)?)),
        None => Ok(SecureDesktop::default()),
    }
}

/// The program of a service with its arguments: Windows gives them as one command line.
fn command_of(service: &Service) -> Result<String, Error> {
    let config = service
        .query_config()
        .map_err(|error| Error::failed("the service could not be read", error))?;
    Ok(config.executable_path.to_string_lossy().into_owned())
}

/// Stops and removes the service, its firewall rule and its programs. This computer's identity and desk stay.
pub fn uninstall() -> Result<(), Error> {
    let manager = manager(ServiceManagerAccess::CONNECT)?;
    if !remove_service(&manager)? {
        tracing::info!("no service named {NAME} was installed");
    }
    if let Err(error) = Rules::named(FIREWALL_RULE).and_then(|rules| rules.remove()) {
        tracing::warn!(%error, "the firewall rule could not be removed");
    }
    if let Err(error) = search_path::remove(&programs::folder()?.to_string_lossy()) {
        tracing::warn!(%error, "the system's Path could not be changed");
    }
    programs::remove()
}

/// How the service is, as anyone may ask.
pub struct Status {
    /// The service's state; none when it is not installed.
    pub state: Option<ServiceState>,
    /// The program it runs, and how.
    pub command: Option<String>,
    pub process: Option<u32>,
    /// The session on the computer's screen, where the core runs.
    pub screen: Option<SessionId>,
    /// Whom the firewall lets in to that program; none when there is no program, or the firewall does not say.
    pub firewall: Option<Firewall>,
    /// Whether other computers can use the lock screen; none when it is not installed.
    pub secure_desktop: Option<SecureDesktop>,
}

pub fn status() -> Result<Status, Error> {
    let manager = manager(ServiceManagerAccess::CONNECT)?;
    // SAFETY: takes nothing and only reads.
    let screen = SessionId::on_screen(unsafe { WTSGetActiveConsoleSessionId() });
    let access = ServiceAccess::QUERY_STATUS | ServiceAccess::QUERY_CONFIG;
    let Some(service) = find(&manager, NAME, access)? else {
        return Ok(Status {
            state: None,
            command: None,
            process: None,
            screen,
            firewall: None,
            secure_desktop: None,
        });
    };
    let running = service
        .query_status()
        .map_err(|error| Error::failed("the service's state could not be read", error))?;
    let command = command_of(&service)?;
    let firewall = programs::program()
        .and_then(|program| firewall_for(&program))
        .inspect_err(|error| tracing::warn!(%error, "the firewall was left out"))
        .ok();
    Ok(Status {
        state: Some(running.current_state),
        secure_desktop: Some(SecureDesktop::of_command_line(&command)),
        command: Some(command),
        process: running.process_id,
        screen,
        firewall,
    })
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(state) = self.state else {
            return writeln!(f, "service: not installed");
        };
        let state = match state {
            ServiceState::Stopped => "stopped",
            ServiceState::StartPending => "starting",
            ServiceState::StopPending => "stopping",
            ServiceState::Running => "running",
            ServiceState::ContinuePending | ServiceState::PausePending | ServiceState::Paused => {
                "paused"
            }
        };
        match self.process {
            Some(process) => writeln!(f, "service: {state} (process {process})")?,
            None => writeln!(f, "service: {state}")?,
        }
        if let Some(command) = &self.command {
            writeln!(f, "program: {command}")?;
        }
        match self.screen {
            Some(session) => writeln!(f, "screen: session {}", session.get())?,
            None => writeln!(f, "screen: no session (Windows is moving it)")?,
        }
        if let Some(secure_desktop) = self.secure_desktop {
            write!(f, "{secure_desktop}")?;
        }
        if let Some(firewall) = &self.firewall {
            write!(f, "{firewall}")?;
        }
        Ok(())
    }
}

fn manager(access: ServiceManagerAccess) -> Result<ServiceManager, Error> {
    ServiceManager::local_computer(None::<&str>, access)
        .map_err(|error| refused("the Service Control Manager could not be reached", &error))
}

/// What to say when Windows refuses something, with what to do about it where there is something.
fn refused(what: &str, error: &windows_service::Error) -> Error {
    match os_error(error) {
        Some(ACCESS_DENIED) => Error::NotAdministrator,
        Some(SERVICE_MARKED_FOR_DELETE) => held_open(),
        _ => Error::failed(what, error),
    }
}

fn held_open() -> Error {
    let what =
        "the service there is deleted but still held open: close the Services window and try again";
    Error::Failed(what.into())
}

fn os_error(error: &windows_service::Error) -> Option<i32> {
    match error {
        windows_service::Error::Winapi(error) => error.raw_os_error(),
        _ => None,
    }
}

/// Removes Burrow 1.x through its own installer, found by the upgrade code every 1.x version shared. Its uninstall
/// stops and removes its service, programs and firewall rules.
fn remove_burrow_1() -> Result<(), Error> {
    for product in burrow_1_products() {
        tracing::info!(%product, "removing Burrow 1.x");
        let code = Command::new(system_program("msiexec.exe"))
            .args(["/x", &product, "/qn", "/norestart"])
            .status()
            .map_err(|error| Error::failed("msiexec could not start", error))?
            .code();
        match code {
            Some(code) if MSI_REMOVED.contains(&code) => {}
            _ => {
                return Err(Error::Failed(format!(
                    "Burrow 1.x ({product}) could not be removed: msiexec ended with {code:?}"
                )));
            }
        }
    }
    Ok(())
}

/// The product codes of the installed Burrow 1.x versions.
fn burrow_1_products() -> Vec<String> {
    let mut products = Vec::new();
    for index in 0.. {
        // A product code in braces and its nul.
        let mut product = [0_u16; 39];
        // SAFETY: the upgrade code ends with a nul; product holds the 39 characters Windows writes.
        let result = unsafe {
            MsiEnumRelatedProductsW(
                w!("{C82EC314-04C9-4F38-964D-59722DB5B381}"),
                None,
                index,
                PWSTR(product.as_mut_ptr()),
            )
        };
        if result == ERROR_NO_MORE_ITEMS.0 {
            break;
        }
        if result != ERROR_SUCCESS.0 {
            tracing::warn!(
                result,
                "the installed Burrow 1.x versions could not all be read"
            );
            break;
        }
        let length = product
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(product.len());
        products.push(String::from_utf16_lossy(&product[..length]));
    }
    products
}

/// Stops and deletes the service named Burrow, whichever program it runs, and waits until it is gone. False when there
/// was none.
fn remove_service(manager: &ServiceManager) -> Result<bool, Error> {
    let access = ServiceAccess::QUERY_STATUS | ServiceAccess::STOP | ServiceAccess::DELETE;
    let Some(service) = find(manager, NAME, access)? else {
        return Ok(false);
    };
    stop(&service)?;
    service
        .delete()
        .map_err(|error| Error::failed("the service there could not be deleted", error))?;
    drop(service);
    // Windows deletes it once nobody holds it open, the Services window included.
    let give_up = Instant::now() + SERVICE_PATIENCE;
    loop {
        match find(manager, NAME, ServiceAccess::QUERY_STATUS) {
            Ok(None) => return Ok(true),
            _ if Instant::now() >= give_up => return Err(held_open()),
            _ => thread::sleep(LOOK_AGAIN),
        }
    }
}

fn stop(service: &Service) -> Result<(), Error> {
    match service.stop() {
        Ok(_) => {}
        Err(error) if os_error(&error) == Some(SERVICE_NOT_ACTIVE) => return Ok(()),
        Err(error) => {
            return Err(Error::failed(
                "the service there could not be stopped",
                error,
            ));
        }
    }
    wait_until_stopped(service)
}

fn wait_until_stopped(service: &Service) -> Result<(), Error> {
    let give_up = Instant::now() + SERVICE_PATIENCE;
    loop {
        let state = service
            .query_status()
            .map_err(|error| Error::failed("the service there could not be read", error))?
            .current_state;
        if state == ServiceState::Stopped {
            return Ok(());
        }
        if Instant::now() >= give_up {
            return Err(Error::Failed("the service there did not stop".into()));
        }
        thread::sleep(LOOK_AGAIN);
    }
}

/// Only the installed program may participate. Never take a path or service name from the network or the window.
fn our_service(access: ServiceAccess) -> Result<Service, Error> {
    let program = programs::program()?;
    let manager = manager(ServiceManagerAccess::CONNECT)?;
    let service = find(&manager, NAME, access | ServiceAccess::QUERY_CONFIG)?
        .ok_or_else(|| Error::Failed("Burrow is not installed".into()))?;
    if std::env::current_exe().as_ref().ok() != Some(&program)
        || !runs(&command_of(&service)?, &program.to_string_lossy())
    {
        return Err(Error::Failed("the installed Burrow does not match".into()));
    }
    Ok(service)
}

/// The service waits for this core to exit. Start a copy of the replacement to wait for the service in turn.
pub fn restart_after_update(stopped: bool) -> Result<(), Error> {
    let service = our_service(ServiceAccess::STOP | ServiceAccess::START)?;
    let mut resume = Command::new(programs::program()?);
    resume.args(["service", "resume-update"]);
    if stopped {
        resume.arg(crate::SHARING_STOPPED);
    }
    let mut child = resume
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|error| Error::failed("the new program could not start", error))?;
    if let Err(error) = service.stop() {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Error::failed("the old service could not stop", error));
    }
    Ok(())
}

/// No reinstall: the registered program, firewall and secure desktop choices stay in place.
pub fn resume_after_update(stopped: bool) -> Result<(), Error> {
    let service = our_service(ServiceAccess::QUERY_STATUS | ServiceAccess::START)?;
    wait_until_stopped(&service)?;
    let args = if stopped {
        &[crate::SHARING_STOPPED][..]
    } else {
        &[]
    };
    service
        .start(args)
        .map_err(|error| Error::failed("the updated service could not start", error))
}

/// The system restarts the service when it fails: after a second, five, then half a minute; a day without failing
/// counts from the first again.
fn restart_on_failure(service: &Service) -> Result<(), Error> {
    let restart = |seconds| ServiceAction {
        action_type: ServiceActionType::Restart,
        delay: Duration::from_secs(seconds),
    };
    service
        .update_failure_actions(ServiceFailureActions {
            reset_period: ServiceFailureResetPeriod::After(Duration::from_hours(24)),
            reboot_msg: None,
            command: None,
            actions: Some(vec![restart(1), restart(5), restart(30)]),
        })
        .and_then(|()| service.set_failure_actions_on_non_crash_failures(true))
        .map_err(|error| Error::failed("the service's restarts could not be set", error))
}

fn system_program(name: &str) -> PathBuf {
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    PathBuf::from(windows).join("System32").join(name)
}

/// Lets the other computers reach `program`. What `allowed` does not say stays as the rule there has it: a rule somebody
/// narrowed stays narrow, and one that is open on every network does not shut on a computer that needs it.
fn allow_through_firewall(
    program: &Path,
    listens: &RangeInclusive<u16>,
    allowed: Choice,
) -> Result<Firewall, Error> {
    let put = || {
        let rules = Rules::named(FIREWALL_RULE)?;
        let scope = allowed.over(rules.scope_for(program)?);
        rules.put(program, listens, &scope)?;
        Ok(Firewall {
            rule: Some(scope),
            on: rules.networks_now()?,
        })
    };
    put().map_err(|error: windows::core::Error| {
        Error::failed("the firewall rule could not be added", error)
    })
}

fn firewall_for(program: &Path) -> Result<Firewall, Error> {
    let read = || {
        let rules = Rules::named(FIREWALL_RULE)?;
        Ok(Firewall {
            rule: rules.scope_for(program)?,
            on: rules.networks_now()?,
        })
    };
    read().map_err(|error: windows::core::Error| {
        Error::failed("the firewall could not be read", error)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Another name than Burrow's, and a program that is not there. Windows would delete it only once nobody holds it open,
    /// as the Services window does.
    #[test]
    #[ignore = "makes a service for a moment, as an administrator"]
    fn a_service_that_is_held_open_is_installed_again_and_keeps_its_choice() {
        let name = "Burrow test service";
        let program = Path::new(r"C:\Program Files\Burrow test\nobody.exe");
        let manager = manager(ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE)
            .expect("an administrator");
        let install = |choice: SecureDesktop| {
            let arguments = [&["service", "run"], choice.arguments()].concat();
            register(&manager, name, program, &arguments).map(drop)
        };
        install(SecureDesktop::Shut).expect("an administrator makes services");
        let window = find(&manager, name, ServiceAccess::DELETE);
        let window = window.expect("it is opened").expect("it is there");

        let kept = secure_desktop_there(&manager, name).expect("it is read");
        let again = install(kept);
        let after = secure_desktop_there(&manager, name).expect("it is read");
        let opened = install(SecureDesktop::Open);
        let open = secure_desktop_there(&manager, name).expect("it is read");
        window.delete().expect("an administrator deletes services");
        let too_late = install(SecureDesktop::Shut);

        assert_eq!((kept, after), (SecureDesktop::Shut, SecureDesktop::Shut));
        assert!(again.is_ok() && opened.is_ok(), "{again:?} {opened:?}");
        assert_eq!(open, SecureDesktop::Open);
        let told = too_late
            .expect_err("it is deleted, and held open")
            .to_string();
        assert!(told.contains("close the Services window"), "{told}");
    }
}
