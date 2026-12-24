use std::collections::VecDeque;
use std::net::SocketAddr;
use std::time::Duration;

use burrow_domain::{
    Cell, ComputerId, Delivery, Desk, Edge, Fingerprint, Heard, Nearby, Notice, NoticeKind,
    PAIRING_PATIENCE, Placed, PortNumber, PortRange, SHELF_CAPACITY, Timestamp, is_startup_burst,
};

use crate::connections::{Arrival, Connections, Standing};
use crate::dialing::Dialing;
use crate::effect::Effect;
use crate::logged::{NOT_HEARD, Short, name_of, name_of_id, short_id, side};
use crate::msg::Msg;
use crate::port::store;
use crate::port::transport::{self, ConnectionId, Direction, KeyExchange, Message, Peer};
use crate::snapshot::{
    CertificateThere, DiscoveryStatus, InputStatus, ListeningStatus, RemoteDesktopThere,
    WindowNotice,
};
use crate::state::{Control, Phase, State};
use crate::{airdrop, clipboard, control, keys, pairing, remote_desktop};

/// A connection is steady once it has stood this long. Only a steady one is dialed again when it closes: a computer that
/// closes every connection at once would otherwise make this one dial it in a loop.
const STEADY: Duration = Duration::from_secs(5);

/// How many connections to computers that are not on the desk stand at once: as many as the shelf holds. Pairing runs over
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
    let airdrop = airdrop::watch(state, now, effects);
    remote_desktop::watch(state, now, effects);
    control::probe(state, now, effects);
    retry_input(state, now, effects);
    dial_again(state, now, effects);
    let expired = pairing::expire(state, now, effects);
    let settled = pairing::settle(state, effects);
    clipboard::tell_whose_to_take(state, effects);
    control::watch_edges(state, effects);
    control::watch_own_input(state, effects);
    let went = if state.control == control {
        Changed::No
    } else {
        Changed::Yes
    };
    if [decided, airdrop, expired, settled, went].contains(&Changed::Yes) {
        Changed::Yes
    } else {
        Changed::No
    }
}

fn decide(state: &mut State, now: Timestamp, msg: Msg, effects: &mut Vec<Effect>) -> Changed {
    if state.has_quit() {
        return Changed::No;
    }
    if state.phase == Phase::Stopped && is_told_by_a_port(&msg) {
        return Changed::No;
    }
    match msg {
        Msg::Started => start(state, now, effects),
        Msg::NearbyHeard(nearby) => hear(state, now, nearby, effects),
        Msg::NearbyGone(id) => gone(state, &id),
        // The user's own doing: no notice (design/PLAN.md). Ignoring and placing have no effect: a new computer on the
        // shelf is dialed already.
        Msg::Ignore(id) => ignore(state, &id),
        Msg::Place { computer, cell } => place(state, &computer, cell, effects),
        Msg::Move { computer, cell } => move_to(state, &computer, cell, effects),
        Msg::Nudge { computer, toward } => nudge(state, &computer, toward, effects),
        Msg::UndoPlace(id) => take_off(state, now, &id, effects),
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
        Msg::DeskRecalled(kept) => desk_recalled(state, kept),
        Msg::DeskNotKept(error) => {
            tracing::warn!(%error, "the desk was not kept, so the next start will not have it");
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
                takes_clipboards: false,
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
            clipboard::received(state, connection, copied, effects)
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
            control::captured(state, input, effects);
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
                        put_in: put_in && state.inputs > 0,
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
        Msg::Quit => {
            tracing::info!("quitting: stopping every port");
            control::let_go(state, now, effects);
            state.phase = Phase::Quit;
            effects.push(Effect::StopDiscovery);
            effects.push(Effect::StopListening);
            effects.push(Effect::StopInput);
            effects.push(Effect::StopClipboard);
            effects.push(Effect::StopCommands);
            Changed::No
        }
    }
}

/// What a port tells. Once it is stopped, what it told before is still in the mailbox, and none of it stands any more.
fn is_told_by_a_port(msg: &Msg) -> bool {
    matches!(
        msg,
        Msg::NearbyHeard(_)
            | Msg::NearbyGone(_)
            | Msg::DiscoveryFailed(_)
            | Msg::Listening(_)
            | Msg::ListeningFailed(_)
            | Msg::Connected { .. }
            | Msg::Unreachable { .. }
            | Msg::ConnectionClosed(_)
            | Msg::RoundTrip { .. }
            | Msg::CodeChecked { .. }
            | Msg::ClipboardReceived { .. }
            | Msg::Received { .. }
            | Msg::Crossed { .. }
            | Msg::Reached { .. }
            | Msg::Copied(_)
            | Msg::Captured(_)
            | Msg::CaptureReleased
            | Msg::OwnInput
            | Msg::InputChecked(_)
            | Msg::AirDropChecked(_)
            | Msg::WifiChecked { .. }
            | Msg::RemoteDesktopChecked(_)
            | Msg::RemoteDesktopTried(_)
            | Msg::ProgressRead { .. }
    )
}

fn start(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) -> Changed {
    if state.phase != Phase::NotStarted {
        return Changed::No;
    }
    // The kept desk is read before anything is heard, so a computer trusted at an earlier start is on the desk when it
    // is found, and is dialed without being told as news.
    effects.push(Effect::RecallDesk);
    // A terminal reaches the running app whether it shares or not: the desk can be changed while stopped.
    effects.push(Effect::StartCommands);
    effects.push(Effect::ReadSshHosts);
    begin_sharing(state, now, effects);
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

fn begin_sharing(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
    state.phase = Phase::Sharing { since: now };
    state.input = InputStatus::Checking;
    control::set_control(state, now, Control::Here);
    // Computers nearby dial the port mDNS tells, so this computer is told only once it listens.
    effects.push(Effect::Listen(PortRange::AUTO));
    tracing::info!("readying the mouse and keyboard");
    effects.push(Effect::StartInput);
    tracing::info!("watching the clipboard");
    effects.push(Effect::StartClipboard);
}

/// Stopping the ports sends no more events (no `Closed`, no `Gone`), so the core lets go of what stood on them itself.
/// The desk stays: it is what the user placed, not what the network showed.
fn stop_sharing(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) -> Changed {
    if !matches!(state.phase, Phase::Sharing { .. }) {
        return Changed::No;
    }
    tracing::info!("sharing stopped");
    control::let_go(state, now, effects);
    // The last clipboard is a past transfer, so it stays visible when sharing stops.
    state.phase = Phase::Stopped;
    effects.push(Effect::StopDiscovery);
    effects.push(Effect::StopListening);
    effects.push(Effect::StopInput);
    effects.push(Effect::StopClipboard);
    state.input_retry_at = None;
    state.input = InputStatus::Checking;
    state.connections = Connections::new();
    state.asks.clear();
    state.dialing = Dialing::new();
    state.shelf.forget_heard();
    state.listening = ListeningStatus::Off;
    state.discovery = DiscoveryStatus::Off;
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
    tracing::info!(?status, "input access changed");
    for (connection, peer) in state.connections.peers() {
        if pairing::is_paired(state, peer) {
            effects.push(Effect::Send {
                connection,
                message: Message::Access(status),
            });
        }
    }
    Changed::Yes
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

fn desk_recalled(state: &mut State, kept: Result<Vec<Placed>, store::Error>) -> Changed {
    match kept {
        Ok(kept) => {
            state.desk = Desk::restore(state.this_computer.clone(), kept);
            // This computer stands on every desk.
            let others = state.desk.placed().len().saturating_sub(1);
            tracing::info!("the kept desk has {others} other computers");
            Changed::Yes
        }
        Err(error) => {
            tracing::warn!(
                %error,
                "the kept desk could not be read, so this start has a new desk and the next time a computer is placed it replaces the kept one"
            );
            Changed::No
        }
    }
}

fn listening(state: &mut State, port: PortNumber, effects: &mut Vec<Effect>) -> Changed {
    tracing::info!(port = port.get(), "listening for connections");
    state.listening = ListeningStatus::On(port);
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

/// The connection that has to go so that no more than `STRANGERS` stand to computers that are not on the desk. The one
/// that stood longest makes room, once it had the time a pairing may take and asks for none, so that nobody keeps
/// every place for good. When there is none, it is the one that came last: as it closes at once, its computer does not
/// dial it again.
fn one_stranger_too_many(state: &State, now: Timestamp) -> Option<(ConnectionId, Fingerprint)> {
    let strangers = || {
        state
            .connections
            .iter()
            .filter(|kept| state.computer_on_desk(kept.peer.fingerprint).is_none())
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
    if direction == Direction::Dialed {
        state.dialing.reached(address);
    }
    match state.connections.arrive(state.this_fingerprint, standing) {
        Arrival::Kept => {
            if let Some((surplus, stranger)) = one_stranger_too_many(state, now) {
                tracing::info!(
                    name = %name_of(state, stranger),
                    fingerprint = %Short(stranger),
                    "closed: {STRANGERS} computers that are not on the desk are connected already"
                );
                let _ = state.connections.close(surplus);
                effects.push(Effect::CloseConnection(surplus));
                if surplus == id {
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
        Arrival::Replaces(old) => {
            tracing::info!(
                name = %name_of(state, peer.fingerprint),
                "a second connection replaced the first"
            );
            record_key_exchange(state, peer, direction, address);
            effects.push(Effect::CloseConnection(old));
            // Pairing survives, but an up or Leave in flight on the old stream can no longer arrive.
            control::control_lost(state, now, peer.fingerprint, effects);
            pairing::greet(state, peer.fingerprint, effects);
            if pairing::is_paired(state, peer.fingerprint) {
                effects.push(Effect::Send {
                    connection: id,
                    message: Message::Access(state.input),
                });
                remote_desktop::tell(state, id, effects);
            }
            Changed::Yes
        }
        Arrival::Surplus => {
            tracing::debug!(
                name = %name_of(state, peer.fingerprint),
                "a surplus connection to a computer that is connected already was closed"
            );
            effects.push(Effect::CloseConnection(id));
            Changed::No
        }
    }
}

/// How the keys were agreed is kept in the log, and a fall to the classic exchange is warned about (`PLAN.md` §1).
fn record_key_exchange(state: &State, peer: Peer, direction: Direction, address: SocketAddr) {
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

/// A connection that was let go for another one closes without a trace here; only a kept one is followed up.
fn connection_closed(
    state: &mut State,
    now: Timestamp,
    id: ConnectionId,
    effects: &mut Vec<Effect>,
) -> Changed {
    let Some(ended) = state.connections.close(id) else {
        return Changed::No;
    };
    let fingerprint = ended.fingerprint;
    let stood = now.since(ended.since);
    tracing::info!(
        name = %name_of(state, fingerprint),
        fingerprint = %Short(fingerprint),
        seconds = stood.as_secs(),
        "the connection closed"
    );
    control::control_lost(state, now, fingerprint, effects);
    pairing::connection_lost(state, fingerprint);
    // Only a paired computer was told as connected.
    if ended.paired {
        announce_on_desk(state, now, NoticeKind::Disconnected, fingerprint, effects);
    }
    if stood < STEADY {
        tracing::info!(
            name = %name_of(state, fingerprint),
            "closed right after it stood, so it is not dialed again"
        );
        return Changed::Yes;
    }
    // The network may have been quiet for a moment. A computer that left is not on the shelf, so it is not dialed.
    dial(state, &ComputerId::from_fingerprint(fingerprint), effects);
    Changed::Yes
}

/// Kept, and shown only when the computer at the other end is on the desk: nothing else of it reaches the screen.
fn round_trip_measured(
    state: &mut State,
    connection: ConnectionId,
    round_trip: Duration,
) -> Changed {
    let Some(fingerprint) = state.connections.measured(connection, round_trip) else {
        return Changed::No;
    };
    changed_if(state.desk.holds(&ComputerId::from_fingerprint(fingerprint)))
}

fn unreachable(
    state: &mut State,
    now: Timestamp,
    address: SocketAddr,
    reason: &str,
    effects: &mut Vec<Effect>,
) -> Changed {
    let computer = state.dialing.computer_at(address).cloned();
    let name = computer
        .as_ref()
        .map_or(NOT_HEARD, |id| name_of_id(state, id))
        .to_owned();
    tracing::info!(name = %name, %address, reason, "dialing reached no Burrow");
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
    if !state.shelf.ignore(id, &state.desk) {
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
    let Some(on_shelf) = state.shelf.find(id, &state.desk) else {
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
    if !state.desk.place(on_shelf.nearby.computer, cell) {
        tracing::info!(id = %short_id(id), "not placed: the cell is taken");
        return Changed::No;
    }
    tracing::info!(
        name = %name_of_id(state, id),
        column = cell.column(),
        row = cell.row(),
        "placed on the desk"
    );
    pairing::placed(state, id, effects);
    Changed::Yes
}

fn move_to(state: &mut State, id: &ComputerId, cell: Cell, effects: &mut Vec<Effect>) -> Changed {
    let Some(from) = state.desk.find(id).map(|placed| placed.cell) else {
        tracing::info!(name = %name_of_id(state, id), id = %short_id(id), "not moved: it is not on the desk");
        return Changed::No;
    };
    let swapped_with = state.desk.at(cell).map(|placed| placed.computer.id.clone());
    if !pairing::may_move(state, id)
        || swapped_with
            .as_ref()
            .is_some_and(|other| !pairing::may_move(state, other))
    {
        return Changed::No;
    }
    if !state.desk.move_to(id, cell) {
        tracing::info!(name = %name_of_id(state, id), column = cell.column(), row = cell.row(), "not moved: already in this cell, or the middle, where this computer stays");
        return Changed::No;
    }
    let name = name_of_id(state, id);
    if let Some(other) = state.desk.at(from) {
        tracing::info!(%name, column = cell.column(), row = cell.row(), other = %other.computer.name,
            other_column = from.column(), other_row = from.row(), "swapped on the desk");
    } else {
        tracing::info!(%name, column = cell.column(), row = cell.row(), "moved on the desk");
    }
    keep_desk(state, effects);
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
    let moved = state.desk.nudge(id, toward);
    let Some(placed) = state.desk.find(id) else {
        tracing::info!(name = %name_of_id(state, id), id = %short_id(id), "not nudged: it is not on the desk");
        return Changed::No;
    };
    let name = &placed.computer.name;
    let cell = placed.cell;
    if !moved {
        let reason = if state.desk.neighbour(id, toward).is_some() {
            "the cell is taken"
        } else {
            "past the edge of the board"
        };
        tracing::info!(%name, column = cell.column(), row = cell.row(), toward = side(toward), reason, "not nudged");
        return Changed::No;
    }
    tracing::info!(%name, column = cell.column(), row = cell.row(), toward = side(toward), "nudged");
    keep_desk(state, effects);
    pairing::moved(state, id, effects);
    Changed::Yes
}

fn take_off(
    state: &mut State,
    now: Timestamp,
    id: &ComputerId,
    effects: &mut Vec<Effect>,
) -> Changed {
    let name = name_of_id(state, id).to_owned();
    if !state.desk.remove(id) {
        return Changed::No;
    }
    tracing::info!(name = %name, "taken off the desk");
    // The pointer comes home before the pairing ends, so the other computer is told to leave while it still listens.
    if let Some(peer) = state.control.peer()
        && id.is_fingerprint(peer)
    {
        control::control_lost(state, now, peer, effects);
    }
    pairing::taken_off(state, id, effects);
    keep_desk(state, effects);
    Changed::Yes
}

/// The desk is what the next start trusts, so it has to outlive this one. A computer that still waits for its code is not
/// trusted, and is left out.
pub(crate) fn keep_desk(state: &State, effects: &mut Vec<Effect>) {
    let trusted = state
        .desk
        .placed()
        .iter()
        .filter(|placed| !pairing::waits(state, &placed.computer.id))
        .cloned()
        .collect();
    effects.push(Effect::KeepDesk(trusted));
}

/// A computer on the desk that answered at none of its addresses is dialed again after a pause, as long as it is heard
/// nearby: what kept the two apart may be over, and nothing else would tell.
fn dial_again(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
    if !matches!(state.phase, Phase::Sharing { .. }) {
        return;
    }
    for computer in state.dialing.take_due(now, &state.desk) {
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
    let Some(on_shelf) = state.shelf.find(computer, &state.desk) else {
        tracing::debug!(id = %short_id(computer), "not dialing: it is not on the shelf");
        return;
    };
    if on_shelf.standing == burrow_domain::Standing::Ignored {
        tracing::debug!(id = %short_id(computer), "not dialing: the user ignored it");
        return;
    }
    let Some(address) = state
        .dialing
        .start(computer.clone(), on_shelf.nearby.addresses_to_dial())
    else {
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
            // A computer on the desk that comes back is not news: it was found before and the user placed it. It is
            // told as "connected" when its connection stands.
            if !is_quiet(state.phase, now) && !state.desk.holds(&id) {
                let notice = Notice {
                    kind: NoticeKind::FoundNearby,
                    computer,
                };
                announce(state, notice, effects);
            }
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
            Changed::Yes
        }
        Heard::Unchanged | Heard::ThisComputer => Changed::No,
        Heard::Full => {
            tracing::info!(name = %computer.name, "the shelf is full, so this computer stays off it");
            Changed::No
        }
    }
}

/// Right after starting, every computer nearby answers at once: none of that is news.
fn is_quiet(phase: Phase, now: Timestamp) -> bool {
    match phase {
        Phase::Sharing { since } => is_startup_burst(since, now),
        Phase::NotStarted | Phase::Stopped | Phase::Quit => true,
    }
}

/// News about a computer on the desk: it connected, or it dropped off. A computer not on the desk is not news, since
/// its connection is not trusted (`PLAN.md` §0), and neither is the burst that follows starting.
pub(crate) fn announce_on_desk(
    state: &mut State,
    now: Timestamp,
    kind: NoticeKind,
    fingerprint: Fingerprint,
    effects: &mut Vec<Effect>,
) {
    if is_quiet(state.phase, now) {
        return;
    }
    let Some(computer) = state.computer_on_desk(fingerprint) else {
        return;
    };
    let notice = Notice {
        kind,
        computer: computer.clone(),
    };
    announce(state, notice, effects);
}

pub(crate) fn announce(state: &mut State, notice: Notice, effects: &mut Vec<Effect>) {
    match state.window.delivery() {
        Delivery::InWindow => {
            state.notices_shown += 1;
            state.notice = Some(WindowNotice {
                number: state.notices_shown,
                notice,
            });
        }
        Delivery::Os => effects.push(Effect::Notify(notice)),
    }
}

fn changed_if(changed: bool) -> Changed {
    if changed { Changed::Yes } else { Changed::No }
}
