//! Burrow's Windows service as the command line runs it: installing it, the service itself, and the core it starts in
//! the session on the computer's screen.

use anyhow::Context;
use burrow_app::{Msg, SecureDesktop, mailbox, run};
use burrow_commands::{Endpoint, LocalCommands, SshRemote};
use burrow_pipe::Listen;
use burrow_store::FileStore;
use tokio::runtime::Runtime;

#[cfg(not(windows))]
use crate::command::Service;
use crate::core::Core;

/// Runs Burrow's core for the computer's screen, its window coming through `listen` and the terminals to `endpoint`,
/// until the service closes this process's input. `secure_desktop` is what the service was installed with.
#[cfg_attr(
    not(windows),
    expect(
        dead_code,
        reason = "only Windows splits the core from its window; built everywhere so every OS checks it"
    )
)]
pub(crate) fn serve_core(
    listen: impl Listen,
    endpoint: Endpoint,
    store: FileStore,
    secure_desktop: burrow_service::SecureDesktop,
    sharing: burrow_app::Sharing,
    runtime: &Runtime,
) -> anyhow::Result<burrow_app::Ending> {
    let commands = LocalCommands::new(endpoint, runtime.handle().clone());
    // This process is the system's, with nothing of the user's SSH: the terminal that asks has it (#83).
    let remote = SshRemote::through(commands.terminals());
    let core = Core::new(store, runtime.handle().clone(), commands, remote, sharing)?
        .with_secure_desktop(match secure_desktop {
            burrow_service::SecureDesktop::Open => SecureDesktop::Open,
            burrow_service::SecureDesktop::Shut => SecureDesktop::Shut,
        });
    let (to_core, inbox) = mailbox();
    let window = burrow_pipe::serve(runtime.handle(), listen, to_core.clone());
    burrow_service::stop_when_input_ends(move || to_core.send(Msg::Quit))
        .context("the core could not listen for the service to stop it")?;
    let (state, ports) = core.ports(Box::new(window.presenter), Box::new(window.notifier));
    let ending = run(state, ports, &inbox);
    tracing::info!("the core stopped");
    Ok(ending)
}

#[cfg(not(windows))]
pub(crate) fn run_command(_command: Service) -> anyhow::Result<()> {
    anyhow::bail!(
        "Burrow's service is for Windows; on this OS `burrow` runs the core with its window"
    )
}

#[cfg(windows)]
pub(crate) use on_windows::run_command;

#[cfg(windows)]
mod on_windows {
    use std::env;
    use std::io::{self, Write};

    use anyhow::{Context, anyhow};
    use burrow_commands::Endpoint;
    use burrow_domain::PortRange;
    use burrow_pipe::NamedPipe;
    use burrow_service::{Asked, Config, SecureDesktop};
    use burrow_store::FileStore;

    use super::serve_core;
    use crate::command::{self, Service};
    use crate::{logging, programs};

    /// The service's log and its core's, in this computer's folder.
    const SERVICE_LOG: &str = "service.log";
    const CORE_LOG: &str = "core.log";

    pub(crate) fn run_command(command: Service) -> anyhow::Result<()> {
        match command {
            Service::Install(asked) => install(asked),
            Service::Uninstall => uninstall(),
            Service::Status => status(),
            Service::Run(secure_desktop) => run_service(secure_desktop),
            Service::Core(secure_desktop, sharing) => run_core(secure_desktop, sharing),
            Service::ResumeUpdate(sharing) => {
                burrow_service::resume_after_update(sharing == burrow_app::Sharing::Stopped)?;
                Ok(())
            }
        }
    }

    fn install(asked: Asked) -> anyhow::Result<()> {
        logging::start_in_terminal();
        let program =
            programs::for_the_window().context("this program's path could not be read")?;
        let listens = PortRange::AUTO.first().get()..=PortRange::AUTO.last().get();
        let installed = burrow_service::install(&program, command::RUN, &listens, asked)?;
        let computer = this_computer()?;
        let mut out = io::stdout().lock();
        writeln!(
            out,
            "Burrow's service runs {} and is started.",
            installed.program.display()
        )?;
        write!(out, "{}{}", installed.secure_desktop, installed.firewall)?;
        writeln!(
            out,
            "This computer's identity and desk: {}",
            computer.folder().display()
        )?;
        writeln!(out, "Open the desk with `burrow`, in a new terminal.")?;
        Ok(())
    }

    fn uninstall() -> anyhow::Result<()> {
        logging::start_in_terminal();
        burrow_service::uninstall()?;
        writeln!(
            io::stdout().lock(),
            "Burrow's service is removed. This computer's identity and desk stay in %ProgramData%."
        )?;
        Ok(())
    }

    fn status() -> anyhow::Result<()> {
        logging::start_in_terminal();
        let status = burrow_service::status()?;
        write!(io::stdout().lock(), "{status}")?;
        Ok(())
    }

    /// The service, as the Service Control Manager starts it.
    fn run_service(secure_desktop: SecureDesktop) -> anyhow::Result<()> {
        let computer = this_computer()?;
        logging::start_in(&computer.folder().join(SERVICE_LOG))?;
        let program = env::current_exe().context("this program's path could not be read")?;
        let ran = burrow_service::run(Config {
            program,
            arguments: [command::CORE, secure_desktop.arguments()].concat(),
        });
        if let Err(error) = &ran {
            tracing::error!(%error, "the service could not run");
        }
        Ok(ran?)
    }

    /// The core, as the service starts it: as SYSTEM in the session on the screen.
    fn run_core(secure_desktop: SecureDesktop, sharing: burrow_app::Sharing) -> anyhow::Result<()> {
        let computer = this_computer()?;
        logging::start_in(&computer.folder().join(CORE_LOG))?;
        let ran = crate::network_runtime().and_then(|runtime| {
            let pipe = NamedPipe::create(runtime.handle())
                .map_err(|error| anyhow!("the pipe for the window could not be made: {error}"))?;
            let endpoint = Endpoint::of_this_computer();
            let ending = serve_core(pipe, endpoint, computer, secure_desktop, sharing, &runtime)?;
            if let burrow_app::Ending::Updated(choice) = ending {
                burrow_service::restart_after_update(choice == burrow_app::Sharing::Stopped)?;
            }
            Ok(())
        });
        if let Err(error) = &ran {
            tracing::error!(error = %format!("{error:#}"), "the core could not run");
        }
        ran
    }

    fn this_computer() -> anyhow::Result<FileStore> {
        FileStore::for_this_computer()
            .context("this computer's folder under %ProgramData% could not be made")
    }
}
