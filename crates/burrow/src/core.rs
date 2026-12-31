//! Burrow's core and its adapters, the same whether the desk window is in this process or another.

use std::panic;
use std::time::Duration;

use anyhow::{Context, anyhow};
use burrow_app::port::notifier::Notifier;
use burrow_app::port::presenter::Presenter;
use burrow_app::port::store::IdentityKey;
use burrow_app::{Ports, SecureDesktop, State, identity_key};
use burrow_commands::{LocalCommands, SshRemote};
use burrow_discovery::MdnsDiscovery;
use burrow_input::{LetGo, SystemInputCapture, SystemInputEmulation};
use burrow_net::{Identity, QuicTransport};
use burrow_network::SystemNetwork;
use burrow_rdp::RdpCertificate;
use burrow_store::FileStore;
use tokio::runtime::Handle;

use crate::clock::SystemClock;
use crate::this_computer;

/// How long a panic waits for what was put in to be let go before the process ends.
const LET_GO_ON_PANIC: Duration = Duration::from_millis(300);

/// This computer as the core starts: who it is, and the network that proves it.
pub(crate) struct Core {
    state: State,
    network: SystemNetwork,
    transport: QuicTransport,
    store: FileStore,
    /// The terminal's `burrow key`, `burrow trust` and `burrow pair --ssh`.
    commands: LocalCommands,
    remote: SshRemote,
    updates: burrow_updates::GitHubUpdates,
    shown_certificate: RdpCertificate,
    input_emulation: SystemInputEmulation,
}

impl Core {
    /// Reads this computer's identity key from `store`, or makes and keeps one, and opens the network on `runtime`. A
    /// terminal asks at `commands`, and `remote` reaches the Burrow of another computer over the user's SSH.
    pub(crate) fn new(
        mut store: FileStore,
        runtime: Handle,
        commands: LocalCommands,
        remote: SshRemote,
        sharing: burrow_app::Sharing,
    ) -> anyhow::Result<Self> {
        tracing::info!(
            data_folder = %store.folder().display(),
            "{} {} starting",
            crate::APP_NAME,
            env!("CARGO_PKG_VERSION")
        );
        let key = identity_key(&mut store, || {
            let new = Identity::generate().context("no key for this computer")?;
            Ok::<_, anyhow::Error>(IdentityKey::new(new.key().to_vec()))
        })
        .context("the identity key of this computer could not be kept or read")?;
        let identity = Identity::from_key(key.as_bytes()).map_err(|error| {
            anyhow!("the identity key kept in the data folder cannot be read: {error}")
        })?;
        let fingerprint = identity.fingerprint();
        Ok(Self {
            state: State::starting(this_computer::new(fingerprint), fingerprint, sharing),
            updates: burrow_updates::GitHubUpdates::new(
                runtime.clone(),
                #[cfg(all(windows, target_arch = "x86_64"))]
                burrow_service::for_a_terminal,
            ),
            network: SystemNetwork::new(&key),
            transport: QuicTransport::new(identity, runtime.clone()),
            store,
            commands,
            remote,
            shown_certificate: RdpCertificate::new(runtime),
            input_emulation: SystemInputEmulation::new(),
        })
    }

    /// Whether other computers can use the lock screen here, as Burrow's service was installed.
    pub(crate) fn with_secure_desktop(mut self, choice: SecureDesktop) -> Self {
        self.state.secure_desktop_is(choice);
        if choice == SecureDesktop::Shut {
            self.input_emulation = SystemInputEmulation::without_secure_desktop();
        }
        self
    }

    /// The core's ports, with the window's `presenter` and `notifier`. A panic lets go of what was put in first.
    pub(crate) fn ports(
        self,
        presenter: Box<dyn Presenter>,
        notifier: Box<dyn Notifier>,
    ) -> (State, Ports) {
        let_go_on_panic(self.input_emulation.letting_go());
        let ports = Ports {
            network: Box::new(self.network),
            discovery: Box::new(MdnsDiscovery::new()),
            transport: Box::new(self.transport),
            presenter,
            notifier,
            store: Box::new(self.store),
            clipboard: Box::new(burrow_clipboard::SystemClipboard::default()),
            updates: Box::new(self.updates),
            airdrop: Box::new(burrow_airdrop::SystemAirDrop),
            remote_desktop: Box::new(burrow_remote_desktop::SystemRemoteDesktop::default()),
            shown_certificate: Box::new(self.shown_certificate),
            input_capture: Box::new(SystemInputCapture::new()),
            input_emulation: Box::new(self.input_emulation),
            commands: Box::new(self.commands),
            remote: Box::new(self.remote),
            clock: Box::new(SystemClock::start()),
        };
        (self.state, ports)
    }
}

/// Ask for release before logging the panic. If the emulator thread itself panics, it cannot service the
/// request, and a release build aborts without running its unwinding cleanup.
fn let_go_on_panic(let_go: LetGo) {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let _ = let_go.now(LET_GO_ON_PANIC);
        previous(info);
    }));
}
