use std::collections::VecDeque;

use crate::effect::Effect;
use crate::mailbox::{Inbox, Outbox, Run};
use crate::msg::Msg;
use crate::port::Sink;
use crate::port::airdrop::AirDrop;
use crate::port::clipboard::Clipboard;
use crate::port::clock::Clock;
use crate::port::commands::Commands;
use crate::port::discovery::Discovery;
use crate::port::input_capture::InputCapture;
use crate::port::input_emulation::InputEmulation;
use crate::port::network::Network;
use crate::port::notifier::Notifier;
use crate::port::presenter::Presenter;
use crate::port::remote::Remote;
use crate::port::remote_desktop::RemoteDesktop;
use crate::port::shown_certificate::ShownCertificate;
use crate::port::store::Store;
use crate::port::transport::Transport;
use crate::state::{Ending, State};
use crate::update::{Changed, update};

/// The adapters the loop drives: the real ones in the bin, fakes in the tests.
pub struct Ports {
    pub updates: Box<dyn crate::port::updates::Updates>,
    pub network: Box<dyn Network>,
    pub discovery: Box<dyn Discovery>,
    pub transport: Box<dyn Transport>,
    pub presenter: Box<dyn Presenter>,
    pub notifier: Box<dyn Notifier>,
    pub store: Box<dyn Store>,
    pub input_capture: Box<dyn InputCapture>,
    pub input_emulation: Box<dyn InputEmulation>,
    pub clipboard: Box<dyn Clipboard>,
    pub airdrop: Box<dyn AirDrop>,
    pub remote_desktop: Box<dyn RemoteDesktop>,
    pub shown_certificate: Box<dyn ShownCertificate>,
    pub commands: Box<dyn Commands>,
    pub remote: Box<dyn Remote>,
    pub clock: Box<dyn Clock>,
}

/// The core loop, on the thread that calls it. For each message it reads the clock once, calls `update`, hands each
/// effect to its port and, when something changed, a snapshot to the screen. When the state asks to be woken at a
/// moment and nothing comes by then, the message is `Msg::Woke`. On quit, restart or successful update it returns
/// once every port is stopped.
pub fn run(mut state: State, mut ports: Ports, inbox: &Inbox) -> Ending {
    state.updates =
        crate::updates::Updates::load(ports.updates.installed(), ports.store.automatic_updates());
    if ports.airdrop.exists() {
        state.watch_airdrop();
    }
    if ports.remote_desktop.exists() {
        state.watch_remote_desktop();
    }
    let mut runs = Runs::default();
    let mut effects = Vec::new();
    // What a port answers at once is handled before anything else in the mailbox.
    let mut replies = VecDeque::new();
    let mut msg = Msg::Started;
    loop {
        let now = ports.clock.now();
        let changed = update(&mut state, now, msg, &mut effects);
        for effect in effects.drain(..) {
            perform(effect, &mut ports, &mut runs, &inbox.outbox, &mut replies);
        }
        if changed == Changed::Yes {
            ports.presenter.present(state.snapshot());
        }
        if let Some(ending) = state.ending() {
            return ending;
        }
        msg = replies.pop_front().unwrap_or_else(|| {
            let wait = state.wake_at().map(|at| at.since(now));
            inbox.receive_within(wait).unwrap_or(Msg::Woke)
        });
    }
}

/// The ports that stop and start while the app runs, each with the run it is in. What one told before it stopped may
/// still be in the mailbox when it runs again, and would be taken for news: a connection that is gone, for one that
/// stands.
#[derive(Default)]
struct Runs {
    updates: Run,
    discovery: Run,
    transport: Run,
    clipboard: Run,
    input_capture: Run,
}

/// Begins a new run of a port. The one before is over, as starting again stops first.
fn begin(run: &mut Run, outbox: &Outbox) -> Outbox {
    run.end();
    *run = Run::default();
    outbox.during(run)
}

/// Hands `effect` to its port. What the port answers at once goes into `replies`; a port that can fail in two ways
/// answers twice.
fn perform(
    effect: Effect,
    ports: &mut Ports,
    runs: &mut Runs,
    outbox: &Outbox,
    replies: &mut VecDeque<Msg>,
) {
    match effect {
        Effect::KeepAutomaticUpdates(enabled) => replies.extend(
            ports
                .store
                .keep_automatic_updates(enabled)
                .err()
                .map(Msg::AutomaticUpdatesNotKept),
        ),
        Effect::ListUpdates => {
            ports
                .updates
                .list(sink_to_core(&begin(&mut runs.updates, outbox)));
        }
        Effect::PrepareUpdate(release) => {
            ports
                .updates
                .prepare(release, sink_to_core(&begin(&mut runs.updates, outbox)));
        }
        Effect::InstallUpdate => {
            runs.updates.end();
            replies.push_back(Msg::UpdateInstalled(ports.updates.install()));
        }
        Effect::CancelUpdate => {
            runs.updates.end();
            ports.updates.cancel();
        }
        Effect::WatchNetwork => replies.extend(
            ports
                .network
                .start(sink_to_core(outbox))
                .err()
                .map(Msg::NetworkFailed),
        ),
        Effect::StopNetwork => ports.network.stop(),
        Effect::StartDiscovery {
            this_computer,
            port,
        } => {
            let sink = sink_to_core(&begin(&mut runs.discovery, outbox));
            replies.extend(
                ports
                    .discovery
                    .start(&this_computer, port, sink)
                    .err()
                    .map(Msg::DiscoveryFailed),
            );
        }
        Effect::StopDiscovery => {
            ports.discovery.stop();
            runs.discovery.end();
        }
        Effect::Listen {
            ports: range,
            callers,
        } => {
            let sink = sink_to_core(&begin(&mut runs.transport, outbox));
            replies.push_back(match ports.transport.start(range, callers, sink) {
                Ok(port) => Msg::Listening(port),
                Err(error) => Msg::ListeningFailed(error),
            });
        }
        Effect::StopListening => {
            ports.transport.stop();
            runs.transport.end();
        }
        Effect::Connect(address) => ports.transport.connect(address),
        Effect::CloseConnection(connection) => ports.transport.close(connection),
        Effect::StartClipboard => {
            let sink = sink_to_core(&begin(&mut runs.clipboard, outbox));
            replies.extend(ports.clipboard.start(sink).err().map(Msg::ClipboardFailed));
        }
        Effect::StopClipboard => {
            ports.clipboard.stop();
            runs.clipboard.end();
        }
        Effect::CheckCode { connection, code } => ports.transport.check_code(connection, code),
        Effect::ExpectCode(connection) => ports.transport.expect_code(connection),
        Effect::SendClipboard { connection, copied } => {
            ports.transport.send_clipboard(connection, copied);
        }
        Effect::SetPairing {
            connection,
            pairing,
        } => {
            ports.transport.set_pairing(connection, pairing);
        }
        Effect::WriteClipboard(contents) => ports.clipboard.write(&contents),
        Effect::StartInput => {
            let sink = sink_to_core(&begin(&mut runs.input_capture, outbox));
            let capture = ports.input_capture.start(sink);
            // There is no use for a running emulator without a capture to see the way back.
            let emulation = capture.as_ref().ok().map(|_| ports.input_emulation.start());
            let mut status = ports.input_capture.permissions();
            if !matches!(emulation, Some(Ok(()))) {
                tracing::debug!(?capture, ?emulation, "input did not start");
                if status.controllable() {
                    status = burrow_domain::InputStatus::Unavailable;
                }
            }
            // Never announce working permissions before the initial screen has been checked.
            if let Ok(screen) = capture {
                replies.push_back(Msg::ScreenChanged(screen));
            }
            replies.push_back(Msg::InputChecked(status));
        }
        Effect::OpenInputSettings(permission) => ports.input_capture.open_settings(permission),
        Effect::OpenAirDropSettings => ports.airdrop.open_settings(),
        Effect::CheckAirDrop => ports.airdrop.check(sink_to_core(outbox)),
        Effect::CheckRemoteDesktop => ports.remote_desktop.check(sink_to_core(outbox)),
        Effect::TurnOnRemoteDesktop => ports.remote_desktop.turn_on(sink_to_core(outbox)),
        Effect::ReadRemoteDesktopCertificate => {
            ports.shown_certificate.read(sink_to_core(outbox));
        }
        Effect::CheckWifi { check, connections } => ports.transport.check_wifi(check, connections),
        Effect::ReadProgress { connection, probe } => replies.push_back(Msg::ProgressRead {
            connection,
            probe,
            put_in: ports.input_emulation.take_progress(),
        }),
        Effect::StopInput => {
            ports.input_capture.stop();
            ports.input_emulation.stop();
            runs.input_capture.end();
        }
        Effect::WatchEdges(edges) => ports.input_capture.watch(&edges),
        Effect::Send {
            connection,
            message,
        } => ports.transport.send(connection, message),
        Effect::ReleaseCapture => ports.input_capture.release(),
        Effect::ReleaseCaptureTo { edge, along } => ports.input_capture.release_to(edge, along),
        Effect::KeepCapture => ports.input_capture.keep(),
        Effect::WatchOwnInput(watch) => ports.input_capture.watch_own_input(watch),
        Effect::Enter { edge, along } => {
            if !ports.input_emulation.enter(edge, along) {
                replies.push_back(Msg::EntryRefused);
            }
        }
        Effect::Emulate(input) => ports.input_emulation.emulate(input),
        Effect::ReleaseEmulated => ports.input_emulation.release_all(),
        Effect::BringForward => ports.presenter.bring_forward(),
        Effect::Notify(notice) => ports.notifier.notify(&notice),
        Effect::RecallPlaces => replies.push_back(Msg::PlacesRecalled(ports.store.places())),
        Effect::KeepPlaces(places) => {
            replies.extend(
                ports
                    .store
                    .keep_places(&places)
                    .err()
                    .map(Msg::PlacesNotKept),
            );
        }
        Effect::StartCommands => replies.extend(
            ports
                .commands
                .start(sink_to_core(outbox))
                .err()
                .map(Msg::CommandsFailed),
        ),
        Effect::StopCommands => ports.commands.stop(),
        Effect::Answer { command, answer } => ports.commands.answer(command, answer),
        Effect::ReadSshHosts => replies.push_back(Msg::SshHosts(ports.remote.hosts())),
        Effect::FetchRemoteKey(host) => ports.remote.fetch_key(&host, sink_to_core(outbox)),
        Effect::Introduce {
            host,
            key,
            at,
            replace,
        } => ports
            .remote
            .introduce(&host, &key, at, replace, sink_to_core(outbox)),
    }
}

/// A port's events go into the mailbox as the messages they mean.
fn sink_to_core<E>(outbox: &Outbox) -> Sink<E>
where
    Msg: From<E>,
    E: 'static,
{
    let to_core = outbox.clone();
    Sink::new(move |event| to_core.send(Msg::from(event)))
}
