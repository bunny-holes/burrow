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
/// msiexec's exit codes that mean the product is gone: removed, removed until a restart, or never there.
const MSI_REMOVED: [i32; 3] = [0, 3010, 1605];

/// What installing left on this computer.
pub struct Installed {
    pub program: PathBuf,
    pub firewall: Firewall,
    pub secure_desktop: SecureDesktop,
}

/// Installs the service from `from`, this program, run with `arguments`, and starts it. Burrow 1.x and any service
/// named Burrow go first. The firewall lets in whom `asked` says, on the ports of `listens`.
pub fn install(
    from: &Path,
    arguments: &[&str],
    listens: &RangeInclusive<u16>,
    asked: Asked,
) -> Result<Installed, Error> {
    let manager = manager(ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE)?;
    let secure_desktop = match asked.secure_desktop {
        Some(said) => said,
        None => secure_desktop_there(&manager)?,
    };
    remove_burrow_1()?;
    if remove_service(&manager)? {
        tracing::info!("the service that was there is removed");
    }
    put_in_place(
        &manager,
        from,
        arguments,
        listens,
        asked.allowed,
        secure_desktop,
    )
    .map_err(|error| match (asked.secure_desktop, secure_desktop) {
        // It went with the service that is removed, so the next installation does not find it.
        (None, SecureDesktop::Shut) => Error::Failed(format!(
            "{error}\nInstall again with `{}`, as the service that was there had it.",
            SecureDesktop::Shut.arguments().join(" ")
        )),
        _ => error,
    })
}

/// Puts the program in its folder and makes and starts the service, where there is none.
fn put_in_place(
    manager: &ServiceManager,
    from: &Path,
    arguments: &[&str],
    listens: &RangeInclusive<u16>,
    allowed: Choice,
    secure_desktop: SecureDesktop,
) -> Result<Installed, Error> {
    let program = programs::place(from)?;
    let found = programs::folder().and_then(|folder| {
        search_path::add(&folder.to_string_lossy())
            .map_err(|error| Error::failed("the system's Path could not be changed", error))
    });
    if let Err(error) = found {
        tracing::warn!(%error, "terminals do not find burrow by its name");
    }
    let firewall = allow_through_firewall(&program, listens, allowed)?;
    let service = manager
        .create_service(
            &ServiceInfo {
                name: NAME.into(),
                display_name: NAME.into(),
                service_type: ServiceType::OWN_PROCESS,
                start_type: ServiceStartType::AutoStart,
                error_control: ServiceErrorControl::Normal,
                executable_path: program.clone(),
                launch_arguments: [arguments, secure_desktop.arguments()]
                    .concat()
                    .iter()
                    .map(OsString::from)
                    .collect(),
                dependencies: Vec::new(),
                // LocalSystem.
                account_name: None,
                account_password: None,
            },
            ServiceAccess::CHANGE_CONFIG | ServiceAccess::START | ServiceAccess::QUERY_STATUS,
        )
        .map_err(|error| Error::failed("the service could not be made", error))?;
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

/// What the service there was installed with, or a new one has. One that cannot be read stops the installation: it may
/// have shut other computers out.
fn secure_desktop_there(manager: &ServiceManager) -> Result<SecureDesktop, Error> {
    let there = match manager.open_service(NAME, ServiceAccess::QUERY_CONFIG) {
        Ok(service) => service,
        Err(error) if os_error(&error) == Some(SERVICE_DOES_NOT_EXIST) => {
            return Ok(SecureDesktop::default());
        }
        Err(error) => return Err(Error::failed("the service there could not be read", error)),
    };
    let config = there
        .query_config()
        .map_err(|error| Error::failed("the service there could not be read", error))?;
    Ok(secure_desktop_of(&config.executable_path))
}

/// Windows gives the program of a service with its arguments, as one command line.
fn secure_desktop_of(command: &Path) -> SecureDesktop {
    SecureDesktop::of_command_line(&command.to_string_lossy())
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
    pub command: Option<PathBuf>,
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
    let service = match manager.open_service(
        NAME,
        ServiceAccess::QUERY_STATUS | ServiceAccess::QUERY_CONFIG,
    ) {
        Ok(service) => service,
        Err(error) if os_error(&error) == Some(SERVICE_DOES_NOT_EXIST) => {
            return Ok(Status {
                state: None,
                command: None,
                process: None,
                screen,
                firewall: None,
                secure_desktop: None,
            });
        }
        Err(error) => return Err(Error::failed("the service could not be read", error)),
    };
    let running = service
        .query_status()
        .map_err(|error| Error::failed("the service's state could not be read", error))?;
    let config = service
        .query_config()
        .map_err(|error| Error::failed("the service's program could not be read", error))?;
    let firewall = programs::program()
        .and_then(|program| firewall_for(&program))
        .inspect_err(|error| tracing::warn!(%error, "the firewall was left out"))
        .ok();
    Ok(Status {
        state: Some(running.current_state),
        secure_desktop: Some(secure_desktop_of(&config.executable_path)),
        command: Some(config.executable_path),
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
            writeln!(f, "program: {}", command.display())?;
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
    ServiceManager::local_computer(None::<&str>, access).map_err(|error| {
        if os_error(&error) == Some(ACCESS_DENIED) {
            Error::NotAdministrator
        } else {
            Error::failed("the Service Control Manager could not be reached", error)
        }
    })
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
    let service = match manager.open_service(NAME, access) {
        Ok(service) => service,
        Err(error) if os_error(&error) == Some(SERVICE_DOES_NOT_EXIST) => return Ok(false),
        Err(error) if os_error(&error) == Some(ACCESS_DENIED) => {
            return Err(Error::NotAdministrator);
        }
        Err(error) => {
            return Err(Error::failed(
                "the service there could not be opened",
                error,
            ));
        }
    };
    stop(&service)?;
    service
        .delete()
        .map_err(|error| Error::failed("the service there could not be deleted", error))?;
    drop(service);
    // Windows deletes it once nobody holds it open, the Services window included.
    let give_up = Instant::now() + SERVICE_PATIENCE;
    loop {
        match manager.open_service(NAME, ServiceAccess::QUERY_STATUS) {
            Err(error) if os_error(&error) == Some(SERVICE_DOES_NOT_EXIST) => return Ok(true),
            _ if Instant::now() >= give_up => {
                return Err(Error::Failed(
                    "the service there is deleted but still held open: close the Services window and try again".into(),
                ));
            }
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
