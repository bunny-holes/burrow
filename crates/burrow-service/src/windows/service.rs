//! The service as the Service Control Manager runs it: it says how it is, hears what happens to the sessions, and does
//! what the supervisor decides.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use windows::Win32::System::RemoteDesktop::WTSGetActiveConsoleSessionId;
use windows_service::service::{
    ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{
    self, ServiceControlHandlerResult, ServiceStatusHandle,
};
use windows_service::{define_windows_service, service_dispatcher};

use super::core::Core;
use super::{Error, NAME};
use crate::supervisor::{Action, Event, STOP_PATIENCE, SessionId, Supervisor};

/// What the Service Control Manager is told to wait for past the core's own time to stop.
const STOP_SLACK: Duration = Duration::from_secs(5);

/// What the service runs as Burrow's core.
pub struct Config {
    /// The program: this one, where only the administrators may change it.
    pub program: PathBuf,
    /// The arguments that make the program Burrow's core.
    pub arguments: Vec<&'static str>,
}

/// The Service Control Manager calls the service's main function without arguments of this program's own.
static CONFIG: OnceLock<Config> = OnceLock::new();

define_windows_service!(ffi_service_main, service_main);

/// Runs the service, and returns once the system stopped it. Fails at once when this process was not started by the
/// Service Control Manager.
pub fn run(config: Config) -> Result<(), Error> {
    CONFIG
        .set(config)
        .map_err(|_| Error::Failed("the service runs once in a process".into()))?;
    service_dispatcher::start(NAME, ffi_service_main)
        .map_err(|error| Error::failed("only the Service Control Manager runs the service", error))
}

fn service_main(arguments: Vec<OsString>) {
    let Some(config) = CONFIG.get() else {
        return;
    };
    let stopped = arguments
        .into_iter()
        .any(|arg| arg == crate::SHARING_STOPPED);
    if let Err(error) = supervise(config, stopped) {
        tracing::error!(%error, "the service could not tell the system how it is");
    }
}

fn supervise(config: &Config, mut stopped: bool) -> windows_service::Result<()> {
    let (events, heard) = mpsc::channel();
    let told = events.clone();
    let status = service_control_handler::register(NAME, move |control| {
        let event = match control {
            ServiceControl::Stop | ServiceControl::Shutdown => Event::StopAsked,
            ServiceControl::SessionChange(change) => {
                tracing::debug!(reason = ?change.reason, session = change.notification.session_id, "a session changed");
                Event::SessionChanged
            }
            ServiceControl::Interrogate => return ServiceControlHandlerResult::NoError,
            _ => return ServiceControlHandlerResult::NotImplemented,
        };
        let _ = told.send(event);
        ServiceControlHandlerResult::NoError
    })?;
    tell(status, ServiceState::Running)?;
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "the service started");

    let mut supervisor = Supervisor::default();
    let mut core: Option<Core> = None;
    let mut event = Event::Started;
    loop {
        match event {
            Event::CoreEnded => core = None,
            Event::StopAsked => tell(status, ServiceState::StopPending)?,
            Event::Started | Event::SessionChanged | Event::Woke => {}
        }
        let screen = on_screen();
        match supervisor.handle(event, Instant::now(), screen) {
            Some(Action::Start(session)) => {
                let ended = events.clone();
                let mut arguments = config.arguments.clone();
                if stopped {
                    arguments.push(crate::SHARING_STOPPED);
                }
                let started = Core::start(&config.program, &arguments, session, move || {
                    let _ = ended.send(Event::CoreEnded);
                });
                match started {
                    Ok(started) => {
                        tracing::info!(session = session.get(), "the core started");
                        stopped = false;
                        core = Some(started);
                    }
                    Err(error) => {
                        tracing::error!(%error, session = session.get(), "the core did not start");
                        let _ = events.send(Event::CoreEnded);
                    }
                }
            }
            Some(Action::Stop) => {
                tracing::info!(
                    screen = screen.map(SessionId::get),
                    "telling the core to stop"
                );
                if let Some(core) = &mut core {
                    core.tell_to_stop();
                }
            }
            Some(Action::End) => {
                tracing::warn!("the core did not stop in time: ending it");
                if let Some(core) = &core {
                    core.end();
                }
            }
            Some(Action::Done) => break,
            None => {}
        }
        event = next(&heard, supervisor.wake_at());
    }
    tracing::info!("the service stopped");
    tell(status, ServiceState::Stopped)
}

/// The next event, or `Woke` at `wake_at`. The loop holds a sender, so the channel never closes; were it to, the
/// service would stop.
fn next(heard: &Receiver<Event>, wake_at: Option<Instant>) -> Event {
    match wake_at {
        None => heard.recv().unwrap_or(Event::StopAsked),
        Some(at) => match heard.recv_timeout(at.saturating_duration_since(Instant::now())) {
            Ok(event) => event,
            Err(RecvTimeoutError::Timeout) => Event::Woke,
            Err(RecvTimeoutError::Disconnected) => Event::StopAsked,
        },
    }
}

/// The session on the computer's screen.
fn on_screen() -> Option<SessionId> {
    // SAFETY: takes nothing and only reads.
    SessionId::on_screen(unsafe { WTSGetActiveConsoleSessionId() })
}

fn tell(status: ServiceStatusHandle, state: ServiceState) -> windows_service::Result<()> {
    let (controls_accepted, wait_hint) = match state {
        ServiceState::Running => (
            ServiceControlAccept::STOP
                | ServiceControlAccept::SHUTDOWN
                | ServiceControlAccept::SESSION_CHANGE,
            Duration::ZERO,
        ),
        ServiceState::StopPending => (ServiceControlAccept::empty(), STOP_PATIENCE + STOP_SLACK),
        _ => (ServiceControlAccept::empty(), Duration::ZERO),
    };
    status.set_service_status(ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: state,
        controls_accepted,
        exit_code: ServiceExitCode::Win32(0),
        checkpoint: 0,
        wait_hint,
        process_id: None,
    })
}
