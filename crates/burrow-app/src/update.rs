use std::collections::VecDeque;
use std::net::SocketAddr;
use std::time::Duration;

use burrow_domain::{
    Cell, ComputerId, Edge, Fingerprint, Heard, Nearby, NoticeKind, PAIRING_PATIENCE, PortNumber,
    SHELF_CAPACITY, Timestamp,
};

use crate::connections::{Arrival, Ended, Standing};
use crate::effect::Effect;
use crate::logged::{NOT_HEARD, Short, name_of, name_of_id, short_id, side};
use crate::msg::Msg;
use crate::port::input_capture::Screen;
use crate::port::transport::{self, ConnectionId, Direction, KeyExchange, Message, Peer};
use crate::snapshot::{
    CertificateThere, DiscoveryStatus, InputStatus, ListeningStatus, RemoteDesktopThere,
};
use crate::state::{Control, Ending, Phase, State};
use crate::{airdrop, clipboard, control, keys, news, pairing, places, remote_desktop, tailscale};

/// A connection is steady once it has stood this long. Only a steady one is dialed again as soon as it closes: a computer
/// that closes every connection at once would otherwise make this one dial it in a loop. After any other the computer is
/// left alone for a while first (`dialing`).
pub(crate) const STEADY: Duration = Duration::from_secs(5);

/// How many connections to computers this one does not know stand at once: as many as the shelf holds. Pairing runs over
/// them, so any program on the network can open them, and each keeps some of this computer's memory (#143).
const STRANGERS: usize = SHELF_CAPACITY;

/// How often the mouse and keyboard are started again while the OS has not allowed them, so allowing them in System
/// Settings is enough: the app need not be started again.
const INPUT_RETRY: Duration = Duration::from_secs(2);

/// Whether the screen has something new to show.
#[must_use]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Changed {
    Yes,
    No,
}

/// Every decision the app makes. `now` is the only time it knows; what it wants done goes into `effects`.
pub fn update(state: &mut State, now: Timestamp, msg: Msg, effects: &mut Vec<Effect>) -> Changed {
    // Control changes in many places; the screen shows which way it went, so any change of it is news.
    let control = state.control;
    control::check_quiet(state, now, effects);
    let decided = decide(state, now, msg, effects);
    state.updates.check(now, effects);
    let airdrop = airdrop::watch(state, now, effects);
    remote_desktop::watch(state, now, effects);
    control::probe(state, now, effects);
    retry_input(state, now, effects);
    dial_again(state, now, effects);
    tailscale::watch(state, now, effects);
    let expired = pairing::expire(state, now, effects);
    let settled = pairing::settle(state, effects);
    let told = news::tell(state, now, effects);
    pairing::tell_pairing(state, effects);
    control::watch_edges(state, effects);
    control::watch_own_input(state, effects);
    let went = if state.control == control {
        Changed::No
    } else {
        Changed::Yes
    };
    if [decided, airdrop, expired, settled, told, went].contains(&Changed::Yes) {
        Changed::Yes
    } else {
        Changed::No
    }
}

fn decide(state: &mut State, now: Timestamp, msg: Msg, effects: &mut Vec<Effect>) -> Changed {
    if state.ending().is_some() {
        return Changed::No;
    }
    if state.phase == Phase::Stopped && is_told_by_a_port(&msg)
        || !places::is_open(state) && is_told_nearby(&msg)
        || places::callers(state).is_none() && is_told_by_the_transport(&msg)
    {
        return Changed::No;
    }
    match msg {
        Msg::Started => start(state, now, effects),
        Msg::SetAutomaticUpdates(enabled) => state.updates.set(now, enabled, effects),
        Msg::AutomaticUpdatesNotKept(error) => {
            tracing::warn!(%error, "automatic update choice applies only until quit");
            state.updates.setting.status = crate::UpdateStatus::NotSaved;
            Changed::Yes
        }
        Msg::Update(event) => state.updates.heard(now, event, effects),
        Msg::UpdateInstalled(result) => {
            if !state.updates.installing() {
                return Changed::No;
            }
            match result {
                Ok(()) => end(state, now, Ending::Updated(state.sharing()), effects),
                Err(error) => state.updates.failed(now, error),
            }
        }
        Msg::NetworkLeft => places::network_left(state, now, effects),
        Msg::NetworkSettled(network) => places::network_settled(state, now, network, effects),
        Msg::NetworkFailed(error) => places::network_failed(state, now, &error, effects),
        Msg::TailscaleTold(here) => tailscale::told(state, now, here, effects),
        Msg::MakePlace {
            network,
            name,
            mark,
        } => places::make(state, now, network, name, mark, effects),
        Msg::JoinPlace { network, place } => places::join(state, now, network, place, effects),
        Msg::ForgetNetwork(network) => places::forget_network(state, now, network, effects),
        Msg::RenamePlace { place, name, mark } => places::rename(state, place, name, mark, effects),
        Msg::ForgetPlace(place) => places::forget(state, now, place, effects),
        Msg::NearbyHeard(nearby) => hear(state, now, nearby, effects),
        Msg::NearbyGone(id) => gone(state, &id),
        // The user's own doing: no notice (design/PLAN.md). Ignoring and placing have no effect: a new computer on the
        // shelf is dialed already.
        Msg::Ignore(id) => ignore(state, &id),
        Msg::Place { computer, cell } => place(state, &computer, cell, effects),
        Msg::Move { computer, cell } => move_to(state, &computer, cell, effects),
        Msg::Nudge { computer, toward } => nudge(state, &computer, toward, effects),
        Msg::UndoPlace(id) => pairing::placing_undone(state, now, &id, effects),
        Msg::EndPairing(id) => pairing::ended_by_user(state, now, &id, effects),
        Msg::EnterPairingCode {
            computer,
            code,
            replacing,
        } => pairing::code_entered(state, &computer, code, replacing, effects),
        Msg::DeclinePairing(computer) => pairing::declined_by_user(state, &computer, effects),
        Msg::CodeChecked {
            connection,
            typed,
            verdict,
        } => pairing::code_checked(state, now, connection, typed, verdict, effects),
        Msg::CopyKey => keys::copy_key(state, effects),
        Msg::KeyPasted(key) => keys::pasted(state, key),
        Msg::TrustPastedKey => keys::trust_pasted(state, now, effects),
        Msg::ForgetPastedKey => keys::forget_pasted(state),
        Msg::PairOverSsh { computer, replace } => {
            keys::pair_over_ssh(state, &computer, replace, effects)
        }
        Msg::SshHosts(hosts) => {
            tracing::info!(hosts = hosts.len(), "read the hosts of the SSH config");
            state.ssh_hosts = hosts;
            Changed::Yes
        }
        Msg::RemoteKeyHeard { host, key } => {
            keys::remote_key_heard(state, now, &host, key, effects)
        }
        Msg::Introduced { host, result } => keys::introduced(state, &host, result, effects),
        Msg::Command { command, asked } => keys::command(state, now, command, asked, effects),
        Msg::CommandsFailed(error) => {
            tracing::warn!(%error, "commands from a terminal cannot be taken");
            Changed::No
        }
        Msg::PlacesRecalled(kept) => places::recalled(state, kept),
        Msg::PlacesNotKept(error) => {
            tracing::warn!(%error, "the places were not kept, so the next start will not have what changed");
            Changed::No
        }
        Msg::Restore(id) => restore(state, &id, effects),
        Msg::DiscoveryFailed(error) => {
            tracing::warn!(%error, "looking nearby stopped");
            state.discovery = DiscoveryStatus::Failed(error);
            Changed::Yes
        }
        Msg::Listening(port) => listening(state, port, effects),
        Msg::ListeningFailed(error) => listening_failed(state, error),
        Msg::Connected {
            connection,
            peer,
            direction,
            address,
        } => connected(
            state,
            Standing {
                id: connection,
                peer,
                direction,
                address,
                since: now,
                round_trips: VecDeque::new(),
                paired: false,
                input: InputStatus::Checking,
                remote_desktop: RemoteDesktopThere::NotSaid,
                remote_desktop_certificate: CertificateThere::NotAsked,
                told_paired: false,
            },
            effects,
        ),
        Msg::ConnectionClosed(id) => connection_closed(state, now, id, effects),
        Msg::RoundTrip {
            connection,
            round_trip,
        } => round_trip_measured(state, connection, round_trip),
        Msg::Unreachable { address, reason } => unreachable(state, now, address, &reason, effects),
        Msg::ClipboardReceived { connection, copied } => {
            clipboard::received(state, now, connection, copied, effects)
        }
        Msg::Received {
            connection,
            message,
        } => received(state, now, connection, message, effects),
        Msg::Crossed { edge, along } => {
            control::crossed(state, now, edge, along, effects);
            Changed::No
        }
        Msg::Reached { edge, along } => {
            control::reached(state, edge, along, effects);
            Changed::No
        }
        Msg::Captured(input) => {
            control::captured(state, now, input, effects);
            Changed::No
        }
        Msg::CaptureReleased => {
            control::capture_released(state, now, effects);
            Changed::No
        }
        Msg::OwnInput => {
            control::own_input(state, now, effects);
            Changed::No
        }
        Msg::Woke => Changed::No,
        Msg::Copied(copied) => clipboard::copied(state, &copied, effects),
        Msg::ClipboardFailed(error) => {
            tracing::warn!(%error, "clipboard watching could not start");
            Changed::No
        }
        Msg::EntryRefused => {
            if matches!(state.control, Control::Receiving { .. }) {
                control::let_go(state, now, effects);
            }
            Changed::No
        }
        Msg::ScreenChanged(screen) => screen_changed(state, now, screen, effects),
        Msg::InputChecked(status) => input_checked(state, now, status, effects),
        // The user may look at a permission that is on as well, to check it or turn it off.
        Msg::OpenInputSettings(permission) => {
            effects.push(Effect::OpenInputSettings(permission));
            Changed::No
        }
        Msg::OpenAirDropSettings => airdrop::open_settings(state, effects),
        Msg::AirDropChecked(visibility) => airdrop::checked(state, visibility, effects),
        Msg::WifiChecked { check, over_wifi } => airdrop::wifi_checked(state, check, over_wifi),
        Msg::RemoteDesktopChecked(status) => {
            remote_desktop::checked(state, status, effects);
            Changed::No
        }
        Msg::RemoteDesktopTried(status) => {
            remote_desktop::tried(state, status, effects);
            Changed::No
        }
        Msg::RemoteDesktopShows(certificate) => {
            remote_desktop::shows(state, certificate, effects);
            Changed::No
        }
        Msg::TurnOnRemoteDesktop(computer) => remote_desktop::turn_on(state, &computer, effects),
        Msg::OpenRemoteDesktop(computer) => remote_desktop::open(state, &computer, effects),
        Msg::ProgressRead {
            connection,
            probe,
            put_in,
        } => {
            if let Control::Receiving { from } = state.control
                && state.connections.connection_to(from) == Some(connection)
            {
                effects.push(Effect::Send {
                    connection,
                    message: Message::Progress {
                        probe,
                        // A hand can stop at the edge to wait for the lock screen. Its actual
                        // cursor entry is progress even before the first keystroke.
                        put_in: put_in
                            && (state.inputs > 0
                                || matches!(state.screen, Screen::Locked | Screen::Asleep)),
                    },
                });
            }
            Changed::No
        }
        Msg::WindowFocus(focus) => {
            state.window = focus;
            Changed::No
        }
        Msg::StartSharing => start_sharing(state, now, effects),
        Msg::StopSharing => stop_sharing(state, now, effects),
        Msg::BringPointerBack => {
            control::bring_back(state, now, effects);
            Changed::No
        }
        Msg::Quit => end(state, now, Ending::Quit, effects),
        Msg::StartAgain => end(state, now, Ending::StartAgain, effects),
    }
}

fn end(state: &mut State, now: Timestamp, ending: Ending, effects: &mut Vec<Effect>) -> Changed {
    tracing::info!(?ending, "ending: stopping every port");
    control::let_go(state, now, effects);
    state.updates.stop(effects);
    state.phase = Phase::Over(ending);
    effects.push(Effect::StopNetwork);
    effects.push(Effect::StopDiscovery);
    effects.push(Effect::StopListening);
    effects.push(Effect::StopInput);
    effects.push(Effect::StopClipboard);
    effects.push(Effect::StopCommands);
    Changed::No
}

/// What a port tells that runs while sharing is on. Once it is stopped, what it told before is still in the mailbox, and
/// none of it stands any more. Which network this computer is on, and how its Tailscale is, is told whether it shares or
/// not, and the answer to a reading of `AirDrop` ends that reading whenever it comes (`airdrop::checked`).
fn is_told_by_a_port(msg: &Msg) -> bool {
    is_told_nearby(msg)
        || is_told_by_the_transport(msg)
        || matches!(
            msg,
            Msg::Crossed { .. }
                | Msg::Reached { .. }
                | Msg::Captured(_)
                | Msg::CaptureReleased
                | Msg::OwnInput
                | Msg::EntryRefused
                | Msg::ScreenChanged(_)
                | Msg::InputChecked(_)
                | Msg::RemoteDesktopChecked(_)
                | Msg::RemoteDesktopTried(_)
                | Msg::ProgressRead { .. }
        )
}

/// What is told only at a place, where this computer shares (`places`): of the computers nearby, of what is copied, and of
/// what goes only over connections to them.
fn is_told_nearby(msg: &Msg) -> bool {
    matches!(
        msg,
        Msg::NearbyHeard(_)
            | Msg::NearbyGone(_)
            | Msg::DiscoveryFailed(_)
            | Msg::CodeChecked { .. }
            | Msg::ClipboardReceived { .. }
            | Msg::Copied(_)
            | Msg::WifiChecked { .. }
    )
}

/// What the transport tells, which runs outside of every place too while Tailscale is on.
fn is_told_by_the_transport(msg: &Msg) -> bool {
    matches!(
        msg,
        Msg::Listening(_)
            | Msg::ListeningFailed(_)
            | Msg::Connected { .. }
            | Msg::Unreachable { .. }
            | Msg::ConnectionClosed(_)
            | Msg::RoundTrip { .. }
            | Msg::Received { .. }
    )
}

fn start(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) -> Changed {
    let Phase::NotStarted(sharing) = state.phase else {
        return Changed::No;
    };
    state.updates.start(now);
    // The kept places are read before the network is told, so the desk of the one it opens is there by then, with every
    // computer trusted at an earlier start on it.
    effects.push(Effect::RecallPlaces);
    // A terminal reaches the running app whether it shares or not: the desk can be changed while stopped.
    effects.push(Effect::StartCommands);
    effects.push(Effect::ReadSshHosts);
    match sharing {
        crate::Sharing::On => begin_sharing(state, now, effects),
        crate::Sharing::Stopped => state.phase = Phase::Stopped,
    }
    // Told while stopped too: the desk in sight follows the network, shared or not.
    effects.push(Effect::WatchNetwork);
    Changed::Yes
}

fn start_sharing(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) -> Changed {
    if state.phase != Phase::Stopped {
        return Changed::No;
    }
    tracing::info!("sharing started again");
    begin_sharing(state, now, effects);
    Changed::Yes
}

/// The mouse and keyboard are readied wherever this computer is, so that their permissions are asked for at once. The rest
/// waits for a place (`places`).
fn begin_sharing(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
    state.phase = Phase::Sharing { since: now };
    state.input = InputStatus::Checking;
    control::set_control(state, now, Control::Here);
    places::open(state, now, effects);
    tracing::info!("readying the mouse and keyboard");
    effects.push(Effect::StartInput);
}

fn stop_sharing(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) -> Changed {
    if !matches!(state.phase, Phase::Sharing { .. }) {
        return Changed::No;
    }
    tracing::info!("sharing stopped");
    places::close(state, now, effects);
    state.phase = Phase::Stopped;
    effects.push(Effect::StopInput);
    state.input_retry_at = None;
    state.input = InputStatus::Checking;
    Changed::Yes
}

fn input_checked(
    state: &mut State,
    now: Timestamp,
    status: InputStatus,
    effects: &mut Vec<Effect>,
) -> Changed {
    if status.controllable() {
        state.input_retry_at = None;
    } else {
        control::let_go(state, now, effects);
        effects.push(Effect::StopInput);
        state.input_retry_at = Some(now + INPUT_RETRY);
    }
    if state.input == status {
        return Changed::No;
    }
    state.input = status;
    tracing::info!(?status, screen = ?state.screen, "input access changed");
    tell_input_access(state, effects);
    Changed::Yes
}

fn screen_changed(
    state: &mut State,
    now: Timestamp,
    screen: Screen,
    effects: &mut Vec<Effect>,
) -> Changed {
    if state.screen == screen {
        return Changed::No;
    }
    let before = state.input_access();
    state.screen = screen;
    tracing::info!(?screen, "screen state changed");
    // A lock on the sending computer must give its own keyboard back. The receiving
    // computer keeps the same controller through lock and unlock.
    if screen == Screen::Unknown
        || (screen != Screen::Ready && matches!(state.control, Control::Sending { .. }))
    {
        control::let_go(state, now, effects);
    }
    if state.input_access() == before {
        return Changed::No;
    }
    tell_input_access(state, effects);
    Changed::Yes
}

fn tell_input_access(state: &State, effects: &mut Vec<Effect>) {
    let status = state.input_access();
    for (connection, peer) in state.connections.peers() {
        if pairing::is_paired(state, peer) {
            effects.push(Effect::Send {
                connection,
                message: Message::Access(status),
            });
        }
    }
}

/// Starting again stops what started before, so the edges and this computer's own input are told again after it.
fn retry_input(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
    if state.input_retry_at.is_none_or(|at| now < at)
        || !matches!(state.phase, Phase::Sharing { .. })
    {
        return;
    }
    tracing::debug!("starting the mouse and keyboard again");
    state.input_retry_at = None;
    state.watched = [false; Edge::ALL.len()];
    state.watching_own_input = false;
    effects.push(Effect::StartInput);
}

fn listening(state: &mut State, port: PortNumber, effects: &mut Vec<Effect>) -> Changed {
    tracing::info!(port = port.get(), "listening for connections");
    state.listening = ListeningStatus::On(port);
    if !places::is_open(state) {
        return Changed::Yes;
    }
    state.discovery = DiscoveryStatus::Looking;
    effects.push(Effect::StartDiscovery {
        this_computer: state.this_computer.clone(),
        port,
    });
    Changed::Yes
}

/// Without a port nobody can dial this computer, and it cannot dial out either (the same socket), so it is not told
/// to the network.
fn listening_failed(state: &mut State, error: transport::Error) -> Changed {
    tracing::warn!(%error, "not listening for connections");
    state.listening = ListeningStatus::Failed(error);
    Changed::Yes
}

/// The connection that has to go so that no more than `STRANGERS` stand to computers this one does not know. The one that
/// stood longest makes room, once it had the time a pairing may take and asks for none, so that nobody keeps
/// every place for good. When there is none, it is the one that came last: as it closes at once, its computer does not
/// dial it again at once.
fn one_stranger_too_many(state: &State, now: Timestamp) -> Option<(ConnectionId, Fingerprint)> {
    let strangers = || {
        state.connections.iter().filter(|kept| {
            let computer = ComputerId::from_fingerprint(kept.peer.fingerprint);
            !state.places.knows(&computer)
        })
    };
    if strangers().count() <= STRANGERS {
        return None;
    }
    let asks = |fingerprint| state.asks.iter().any(|ask| ask.fingerprint == fingerprint);
    strangers()
        .find(|kept| now.since(kept.since) >= PAIRING_PATIENCE && !asks(kept.peer.fingerprint))
        .or_else(|| strangers().last())
        .map(|kept| (kept.id, kept.peer.fingerprint))
}

fn connected(state: &mut State, standing: Standing, effects: &mut Vec<Effect>) -> Changed {
    let (id, peer, direction, address, now) = (
        standing.id,
        standing.peer,
        standing.direction,
        standing.address,
        standing.since,
    );
    if tailscale::goes_over(state, address) {
        return tailscale::connected(state, standing, effects);
    }
    if !places::is_open(state) {
        tracing::warn!(
            "a connection that does not come over Tailscale was not taken outside of every place"
        );
        effects.push(Effect::CloseConnection(id));
        return Changed::No;
    }
    if direction == Direction::Dialed {
        state.dialing.reached(address);
    }
    match state.connections.arrive(state.this_fingerprint, standing) {
        Arrival::Kept => {
            if let Some((surplus, stranger)) = one_stranger_too_many(state, now) {
                tracing::info!(
                    name = %name_of(state, stranger),
                    fingerprint = %Short(stranger),
                    "closed: {STRANGERS} computers this one does not know are connected already"
                );
                let _ = state.connections.close(surplus);
                effects.push(Effect::CloseConnection(surplus));
                if surplus == id {
                    return Changed::No;
                }
            }
        }
        Arrival::Replaces(before) => {
            tracing::info!(name = %name_of(state, peer.fingerprint), "another connection to it stands");
            lost(state, now, before, effects);
            effects.push(Effect::CloseConnection(before.id));
        }
        Arrival::Surplus => {
            tracing::debug!(
                name = %name_of(state, peer.fingerprint),
                "a surplus connection to a computer that is connected already was closed"
            );
            effects.push(Effect::CloseConnection(id));
            return Changed::No;
        }
    }
    record_key_exchange(state, peer, direction, address);
    if state.computer_on_desk(peer.fingerprint).is_none() {
        tracing::info!(
            name = %name_of(state, peer.fingerprint),
            fingerprint = %Short(peer.fingerprint),
            "connected, but it is not on the desk, so it is not trusted with input"
        );
    }
    // It is told as connected once the two are paired on this connection (`pairing`).
    pairing::greet(state, peer.fingerprint, effects);
    Changed::Yes
}

/// How the keys were agreed is kept in the log, and a fall to the classic exchange is warned about (`PLAN.md` §1).
pub(crate) fn record_key_exchange(
    state: &State,
    peer: Peer,
    direction: Direction,
    address: SocketAddr,
) {
    let name = name_of(state, peer.fingerprint);
    let fingerprint = Short(peer.fingerprint);
    match peer.key_exchange {
        KeyExchange::PostQuantum => {
            tracing::info!(
                name = %name,
                fingerprint = %fingerprint,
                ?direction,
                %address,
                "connected with a post-quantum key exchange"
            );
        }
        KeyExchange::Classic => {
            tracing::warn!(
                name = %name,
                fingerprint = %fingerprint,
                ?direction,
                %address,
                "connected with the classic key exchange only"
            );
        }
    }
}

/// A connection is over: what went over it is let go.
fn lost(state: &mut State, now: Timestamp, ended: Ended, effects: &mut Vec<Effect>) {
    let fingerprint = ended.fingerprint;
    tracing::info!(
        name = %name_of(state, fingerprint),
        fingerprint = %Short(fingerprint),
        seconds = now.since(ended.since).as_secs(),
        "the connection closed"
    );
    control::control_lost(state, now, fingerprint, effects);
    pairing::connection_lost(state, fingerprint);
    // Only a paired computer was told as connected.
    if ended.paired {
        news::announce_on_desk(state, now, NoticeKind::Disconnected, fingerprint, effects);
    }
}

/// A connection that was let go for another one closes without a trace here; only a kept one is followed up.
pub(crate) fn connection_closed(
    state: &mut State,
    now: Timestamp,
    id: ConnectionId,
    effects: &mut Vec<Effect>,
) -> Changed {
    if let Some(changed) = tailscale::closed(state, now, id) {
        return changed;
    }
    let Some(ended) = state.connections.close(id) else {
        return Changed::No;
    };
    lost(state, now, ended, effects);
    let computer = ComputerId::from_fingerprint(ended.fingerprint);
    if now.since(ended.since) < STEADY {
        tracing::info!(
            name = %name_of(state, ended.fingerprint),
            "closed right after it stood, so it is not dialed again at once"
        );
        state.dialing.pause(computer, now);
        return Changed::Yes;
    }
    // The network may have been quiet for a moment. A computer that left is not on the shelf, so it is not dialed.
    dial(state, &computer, effects);
    Changed::Yes
}

/// Kept, and shown only when the computer at the other end is on the desk or paired: nothing else of it reaches the
/// screen.
fn round_trip_measured(
    state: &mut State,
    connection: ConnectionId,
    round_trip: Duration,
) -> Changed {
    let connections = state.connections_with(connection);
    let Some(fingerprint) = connections.measured(connection, round_trip) else {
        return Changed::No;
    };
    let is_on_desk = state.computer_on_desk(fingerprint).is_some();
    changed_if(is_on_desk || pairing::paired_on(state, connection).is_some())
}

fn unreachable(
    state: &mut State,
    now: Timestamp,
    address: SocketAddr,
    reason: &str,
    effects: &mut Vec<Effect>,
) -> Changed {
    if tailscale::goes_over(state, address) {
        tailscale::missed(state, now, address, reason, effects);
        return Changed::No;
    }
    let computer = state.dialing.computer_at(address).cloned();
    let name = computer
        .as_ref()
        .map_or(NOT_HEARD, |id| name_of_id(state, id))
        .to_owned();
    tracing::info!(name = %name, %address, reason, "dialing reached no Burrow");
    if let Some(id) = computer
        .as_ref()
        .filter(|id| state.connections.is_connected_to(id))
    {
        // It dialed this one meanwhile. Another connection would take the place of the one that stands, and what goes over
        // that would be lost: a code on its way to a verdict, the pointer, a clipboard.
        state.dialing.forget(id);
        return Changed::No;
    }
    match state.dialing.missed(address, now) {
        Some(next) => {
            tracing::info!(name = %name, address = %next, "trying the next address");
            effects.push(Effect::Connect(next));
        }
        None if computer.is_some() => {
            tracing::info!(name = %name, "no address of it answered");
        }
        None => {}
    }
    Changed::No
}

fn restore(state: &mut State, id: &ComputerId, effects: &mut Vec<Effect>) -> Changed {
    if !state.shelf.restore(id) {
        return Changed::No;
    }
    tracing::info!(name = %name_of_id(state, id), id = %short_id(id), "taken back from the ignored");
    dial(state, id, effects);
    Changed::Yes
}

fn ignore(state: &mut State, id: &ComputerId) -> Changed {
    if !state.shelf.ignore(id, state.places.desk()) {
        return Changed::No;
    }
    tracing::info!(name = %name_of_id(state, id), id = %short_id(id), "ignored");
    Changed::Yes
}

fn gone(state: &mut State, id: &ComputerId) -> Changed {
    state.dialing.forget(id);
    if state
        .shelf
        .heard()
        .iter()
        .any(|nearby| &nearby.computer.id == id)
    {
        tracing::info!(name = %name_of_id(state, id), id = %short_id(id), "a computer nearby went away");
    }
    changed_if(state.shelf.lose(id))
}

/// Only a new computer goes on the desk: one the user ignored, or one already there, does not.
/// Pairing is `pairing`'s; control is `control`'s and changes nothing on the screen.
fn received(
    state: &mut State,
    now: Timestamp,
    connection: ConnectionId,
    message: Message,
    effects: &mut Vec<Effect>,
) -> Changed {
    if let Some(sender) = state.tailscale.connections.fingerprint_on(connection) {
        return tailscale::received(state, now, connection, sender, &message, effects);
    }
    let said = match message {
        Message::Pair {
            name,
            os,
            cell,
            trust,
        } => pairing::Said::Pair {
            name,
            os,
            cell,
            trust,
        },
        Message::Accepted => pairing::Said::Accepted,
        Message::Taken { cell, by } => pairing::Said::Taken { cell, by },
        Message::Decline => pairing::Said::Decline,
        Message::Unpair => pairing::Said::Unpair,
        Message::Access(status) => {
            if !state.connections.report_input(connection, status) {
                return Changed::No;
            }
            if !status.controllable()
                && state
                    .control
                    .peer()
                    .is_some_and(|peer| state.connections.connection_to(peer) == Some(connection))
            {
                control::let_go(state, now, effects);
            }
            return Changed::Yes;
        }
        Message::RemoteDesktop(status) => {
            return remote_desktop::heard(state, connection, status);
        }
        Message::TurnOnRemoteDesktop => {
            remote_desktop::asked(state, connection, effects);
            return Changed::No;
        }
        Message::TriedRemoteDesktop(status) => {
            return remote_desktop::answered(state, connection, status);
        }
        Message::OpenRemoteDesktop => {
            remote_desktop::asked_to_open(state, connection, effects);
            return Changed::No;
        }
        Message::RemoteDesktopShows(certificate) => {
            return remote_desktop::shown(state, connection, certificate);
        }
        Message::AnswersAt(way) => return tailscale::learn(state, connection, way, effects),
        // Nearby it says so of its desk.
        Message::Trusts => {
            tracing::debug!(
                ?connection,
                "a word of Tailscale's on another connection: left out"
            );
            return Changed::No;
        }
        Message::Enter { .. }
        | Message::Input(_)
        | Message::ReachedEdge { .. }
        | Message::Leave
        | Message::Probe(_)
        | Message::Progress { .. } => {
            // An unpaired connection is heard only on pairing (`PLAN.md` §1).
            match state.connections.fingerprint_on(connection) {
                Some(sender) if pairing::is_paired(state, sender) => {
                    control::received(state, now, connection, &message, effects);
                }
                Some(sender) => tracing::warn!(
                    name = %name_of(state, sender),
                    fingerprint = %Short(sender),
                    "control from a computer not paired with this one: left out"
                ),
                None => tracing::debug!(
                    ?connection,
                    "a message on a connection that does not stand: left out"
                ),
            }
            return Changed::No;
        }
    };
    pairing::received(state, now, connection, said, effects)
}

fn place(state: &mut State, id: &ComputerId, cell: Cell, effects: &mut Vec<Effect>) -> Changed {
    let Some(on_shelf) = state.shelf.find(id, state.places.desk()) else {
        tracing::info!(id = %short_id(id), "not placed: it is not on the shelf");
        return Changed::No;
    };
    match on_shelf.standing {
        burrow_domain::Standing::New => {}
        burrow_domain::Standing::Ignored => {
            tracing::info!(name = %on_shelf.nearby.computer.name, "not placed: the user ignored it");
            return Changed::No;
        }
        burrow_domain::Standing::Placed => {
            tracing::info!(name = %on_shelf.nearby.computer.name, "not placed: it is on the desk already");
            return Changed::No;
        }
    }
    if state.asks.iter().any(|ask| &ask.computer.id == id) {
        tracing::info!(name = %on_shelf.nearby.computer.name, "not placed: it placed this computer first, and its question stands");
        return Changed::No;
    }
    let trusted = pairing::trusts(state, id);
    if !state.places.place(on_shelf.nearby.computer, cell) {
        tracing::info!(id = %short_id(id), "not placed: the cell is taken");
        return Changed::No;
    }
    tracing::info!(
        name = %name_of_id(state, id),
        column = cell.column(),
        row = cell.row(),
        "placed on the desk"
    );
    pairing::placed(state, id, trusted, effects);
    Changed::Yes
}

fn move_to(state: &mut State, id: &ComputerId, cell: Cell, effects: &mut Vec<Effect>) -> Changed {
    let desk = state.places.desk();
    let Some(from) = desk.find(id).map(|placed| placed.cell) else {
        tracing::info!(name = %name_of_id(state, id), id = %short_id(id), "not moved: it is not on the desk");
        return Changed::No;
    };
    let swapped_with = desk.at(cell).map(|placed| placed.computer.id.clone());
    if !pairing::may_move(state, id)
        || swapped_with
            .as_ref()
            .is_some_and(|other| !pairing::may_move(state, other))
    {
        return Changed::No;
    }
    if !state.places.move_to(id, cell) {
        tracing::info!(name = %name_of_id(state, id), column = cell.column(), row = cell.row(), "not moved: already in this cell, or the middle, where this computer stays");
        return Changed::No;
    }
    let name = name_of_id(state, id);
    if let Some(other) = state.places.desk().at(from) {
        tracing::info!(%name, column = cell.column(), row = cell.row(), other = %other.computer.name,
            other_column = from.column(), other_row = from.row(), "swapped on the desk");
    } else {
        tracing::info!(%name, column = cell.column(), row = cell.row(), "moved on the desk");
    }
    places::keep(state, effects);
    pairing::moved(state, id, effects);
    if let Some(other) = swapped_with {
        pairing::moved(state, &other, effects);
    }
    Changed::Yes
}

fn nudge(state: &mut State, id: &ComputerId, toward: Edge, effects: &mut Vec<Effect>) -> Changed {
    if !pairing::may_move(state, id) {
        return Changed::No;
    }
    let moved = state.places.nudge(id, toward);
    let desk = state.places.desk();
    let Some(placed) = desk.find(id) else {
        tracing::info!(name = %name_of_id(state, id), id = %short_id(id), "not nudged: it is not on the desk");
        return Changed::No;
    };
    let name = &placed.computer.name;
    let cell = placed.cell;
    if !moved {
        let reason = if desk.neighbour(id, toward).is_some() {
            "the cell is taken"
        } else {
            "past the edge of the board"
        };
        tracing::info!(%name, column = cell.column(), row = cell.row(), toward = side(toward), reason, "not nudged");
        return Changed::No;
    }
    tracing::info!(%name, column = cell.column(), row = cell.row(), toward = side(toward), "nudged");
    places::keep(state, effects);
    pairing::moved(state, id, effects);
    Changed::Yes
}

/// A computer on the desk that was left alone is dialed again after the pause, as long as it is heard nearby: what kept
/// the two apart may be over, and nothing else would tell.
fn dial_again(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
    if !matches!(state.phase, Phase::Sharing { .. }) {
        return;
    }
    for computer in state.dialing.take_due(now, state.places.desk()) {
        dial(state, &computer, effects);
    }
}

/// Every computer on the shelf the user has not ignored is dialed, placed or not. Not when a connection to it stands.
/// One being dialed already goes on, with the addresses it is heard at now.
pub(crate) fn dial(state: &mut State, computer: &ComputerId, effects: &mut Vec<Effect>) {
    if state.connections.is_connected_to(computer) {
        tracing::debug!(id = %short_id(computer), "not dialing: a connection stands to it");
        return;
    }
    let Some(on_shelf) = state.shelf.find(computer, state.places.desk()) else {
        tracing::debug!(id = %short_id(computer), "not dialing: it is not on the shelf");
        return;
    };
    if on_shelf.standing == burrow_domain::Standing::Ignored {
        tracing::debug!(id = %short_id(computer), "not dialing: the user ignored it");
        return;
    }
    // mDNS may tell the ones of its Tailscale too, over which nothing is shared.
    let mut addresses = on_shelf.nearby.addresses_to_dial();
    addresses.retain(|address| !tailscale::goes_over(state, *address));
    let Some(address) = state.dialing.start(computer.clone(), addresses) else {
        tracing::debug!(id = %short_id(computer), "not dialing: it is being dialed already, or has no address to dial");
        return;
    };
    tracing::info!(name = %on_shelf.nearby.computer.name, %address, "dialing");
    effects.push(Effect::Connect(address));
}

fn hear(state: &mut State, now: Timestamp, nearby: Nearby, effects: &mut Vec<Effect>) -> Changed {
    let computer = nearby.computer.clone();
    let id = computer.id.clone();
    let addresses = nearby.addresses.clone();
    match state.shelf.hear(nearby) {
        Heard::Added => {
            tracing::info!(
                name = %computer.name,
                id = %short_id(&id),
                ?addresses,
                "heard a computer nearby"
            );
            news::found_nearby(state, now, computer, effects);
            dial(state, &id, effects);
            Changed::Yes
        }
        Heard::Updated => {
            tracing::debug!(name = %computer.name, id = %short_id(&id), "a computer nearby told something new");
            dial(state, &id, effects);
            Changed::Yes
        }
        Heard::AddedIgnored => {
            tracing::info!(name = %computer.name, id = %short_id(&id), "heard a computer the user ignored");
            // At another place, perhaps: one that stands on the desk here is dialed.
            dial(state, &id, effects);
            Changed::Yes
        }
        Heard::Unchanged | Heard::ThisComputer => Changed::No,
        Heard::Full => {
            tracing::info!(name = %computer.name, "the shelf is full, so this computer stays off it");
            Changed::No
        }
    }
}

fn changed_if(changed: bool) -> Changed {
    if changed { Changed::Yes } else { Changed::No }
}
