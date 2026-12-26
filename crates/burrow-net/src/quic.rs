mod codes;
mod streams;

use std::collections::HashMap;
use std::net::{SocketAddr, SocketAddrV6};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::transport::{
    Callers, ConnectionId, Direction, Error, Event, Message, Pairing, Peer, Transport, Typed,
    WifiCheck,
};
use burrow_domain::{Copied, Fingerprint, PairingCode, PortNumber, PortRange};
use quinn::crypto::rustls::{HandshakeData, QuicClientConfig, QuicServerConfig};
use quinn::{
    AsyncUdpSocket, ClientConfig, Connection, Endpoint, EndpointConfig, IdleTimeout, ServerConfig,
    TokioRuntime, TransportConfig, VarInt,
};
use rustls::pki_types::CertificateDer;
use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::sync::{Notify, Semaphore, watch};

use crate::identity::Identity;
use crate::pairing;
use crate::peer::{PeerError, Proved, peer_from};
use crate::socket::Listening;
use crate::tls::{TlsError, client_config, server_config};
use crate::wifi;

/// How often a connection says it is still there when nothing else is sent.
const KEEP_ALIVE: Duration = Duration::from_secs(1);
/// How often a standing connection tells the core how long its way there and back takes. It is measured on the
/// keep-alive, which is as often, so no message of ours is sent for it.
const ROUND_TRIP_EVERY: Duration = Duration::from_secs(1);
/// How long a connection may hear nothing before it is over. With a keep-alive every second, five lost in a row means
/// the other computer is gone.
const QUIET_LIMIT_MS: u32 = 5_000;
/// How long a dial may take before it ends as `Unreachable`. The next address of that computer waits behind it, so it is
/// far shorter than `QUIET_LIMIT_MS`. A computer nearby answers within milliseconds, and quinn sends its first packet
/// again after a second, so one that was lost does not end the dial.
const DIAL_PATIENCE: Duration = Duration::from_secs(2);
/// How long dropping the transport waits for the closes `stop` sent to reach the other computers. Past it they learn of
/// the close when the connection goes quiet.
const FAREWELL: Duration = Duration::from_secs(1);
/// The code a computer closes its connections with when it stops.
const CLOSE_STOPPED: VarInt = VarInt::from_u32(0);
/// The code for a connection whose other end could not be read.
const CLOSE_UNREADABLE: VarInt = VarInt::from_u32(1);
/// The code for a connection the core let go, as when it keeps another to the same computer.
const CLOSE_LET_GO: VarInt = VarInt::from_u32(2);
/// The code for a connection whose other end sent a frame that is no message.
const CLOSE_UNSPOKEN: VarInt = VarInt::from_u32(3);
/// How many streams both ways the other end may have open at once: it checks one pairing code at a time (`codes`). The
/// rest go one way each.
const BOTH_WAY_STREAMS: u32 = 1;
/// One for the messages, one for the clipboard on its way, and room for the next while the one it replaces ends.
const ONE_WAY_STREAMS: u32 = 4;
/// What the other end may open until the core takes its clipboards (#143): the stream of its messages, which pairing
/// needs, and one more. A clipboard sent at the moment the two pair can open its stream first, and must not keep the
/// messages out. Either way it is left unread until then.
const BEFORE_TAKEN: u32 = 2;
/// How many connections that others dialed may be on their way to standing at once. The core hears of none of them yet,
/// and each keeps some memory. Nearby it takes milliseconds, so more than this at once is no crowd of computers.
const HANDSHAKES: usize = 32;
/// How much of one stream may be on its way at once, since a key or a pointer movement waits behind what is. Between two
/// computers on Wi-Fi, 4 ms apart there and back, a 30 MB picture added up to 4 ms to that with this much, and up to
/// 30 ms with quinn's usual 1.25 MB. The picture took 1.1 to 1.3 s instead of 0.7 to 1.1 s; a screenshot of 5 MB takes
/// about 0.2 s (2026-12-23).
const UNDER_WAY: u32 = 256 * 1024;
/// QUIC wants a server name; ours is never looked at (the certificate's name is not trusted either).
const SERVER_NAME: &str = "burrow";

/// The Transport port over QUIC: one dual-stack UDP socket both listens and dials, so every computer does both
/// (`PLAN.md` §0). Its tasks run on the runtime the bin hands in. `stop` returns at once; dropping the transport waits up
/// to `FAREWELL` for the closes to go out.
pub struct QuicTransport {
    identity: Identity,
    runtime: Handle,
    running: Option<Running>,
    /// What `stop` closed. Dropping the transport waits for those closes to go out, and the next start listens on its
    /// port.
    closing: Option<Closing>,
    /// Kept across starts, so a number is never handed out twice (the port promises it).
    next_connection: Arc<AtomicU64>,
}

struct Running {
    endpoint: Endpoint,
    listening: Arc<Listening>,
    shared: Arc<Shared>,
}

struct Closing {
    endpoint: Endpoint,
    listening: Arc<Listening>,
}

impl QuicTransport {
    pub fn new(identity: Identity, runtime: Handle) -> Self {
        Self {
            identity,
            runtime,
            running: None,
            closing: None,
            next_connection: Arc::new(AtomicU64::new(0)),
        }
    }

    fn queue(&self, id: ConnectionId, send: impl FnOnce(&Standing) -> bool) {
        let queued = self.running.as_ref().is_some_and(|running| {
            running
                .shared
                .standing
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(&id)
                .is_some_and(send)
        });
        if !queued {
            tracing::trace!("a send to {id:?}, which does not stand, was dropped");
        }
    }

    /// Listens on the port of the start before, whose socket is still there, or else on the first free one.
    fn listen(&mut self, ports: PortRange, callers: Callers) -> Result<Arc<Listening>, Error> {
        let before = self.closing.as_ref().map(|closing| &closing.listening);
        if let Some(before) = before.filter(|before| ports.contains(before.port())) {
            if let Some(listening) = before.hand_on(callers) {
                return Ok(listening);
            }
            // It failed, so no close goes out on it either. Without it its port is free.
            self.closing = None;
        }
        Listening::begin(ports, callers)
    }

    fn configs(&self) -> Result<(ServerConfig, ClientConfig), Error> {
        let quiet = Arc::new(transport_config());
        let server = QuicServerConfig::try_from(Arc::new(failed(server_config(&self.identity))?))
            .map_err(|error| Error::Failed(error.to_string()))?;
        let client = QuicClientConfig::try_from(Arc::new(failed(client_config(&self.identity))?))
            .map_err(|error| Error::Failed(error.to_string()))?;
        let mut server = ServerConfig::with_crypto(Arc::new(server));
        server.transport_config(Arc::clone(&quiet));
        let mut client = ClientConfig::new(Arc::new(client));
        client.transport_config(quiet);
        Ok((server, client))
    }
}

impl Transport for QuicTransport {
    fn start(
        &mut self,
        ports: PortRange,
        callers: Callers,
        sink: Sink<Event>,
    ) -> Result<PortNumber, Error> {
        self.stop();
        let (server, client) = self.configs()?;
        // Sockets and endpoints are made inside the runtime they run on.
        let runtime = self.runtime.clone();
        let _entered = runtime.enter();
        let listening = self.listen(ports, callers)?;
        let socket: Arc<dyn AsyncUdpSocket> = Arc::<Listening>::clone(&listening);
        let mut endpoint = Endpoint::new_with_abstract_socket(
            EndpointConfig::default(),
            Some(server),
            socket,
            Arc::new(TokioRuntime),
        )
        .map_err(|error| Error::Failed(error.to_string()))?;
        endpoint.set_default_client_config(client);
        let shared = Arc::new(Shared::new(
            sink,
            Arc::clone(&self.next_connection),
            self.identity.fingerprint(),
        ));
        self.runtime.spawn(accept(
            endpoint.clone(),
            Arc::clone(&shared),
            Arc::new(Semaphore::new(HANDSHAKES)),
        ));
        let port = listening.port();
        self.running = Some(Running {
            endpoint,
            listening,
            shared,
        });
        Ok(port)
    }

    fn connect(&mut self, address: SocketAddr) {
        let Some(running) = &self.running else {
            tracing::warn!("asked to connect to {address} before starting");
            return;
        };
        tracing::debug!("dialing {address}");
        self.runtime.spawn(dial(
            running.endpoint.clone(),
            address,
            Arc::clone(&running.shared),
        ));
    }

    fn close(&mut self, connection: ConnectionId) {
        let Some(running) = &self.running else {
            return;
        };
        // `hold` tells the core when it has ended, so nothing is sent from here.
        if let Some(standing) = running.shared.standing(connection) {
            standing.close(CLOSE_LET_GO, b"let go");
        }
    }

    fn send(&mut self, connection: ConnectionId, message: Message) {
        self.queue(connection, |standing| standing.outbox.send(message).is_ok());
    }

    fn check_code(&mut self, connection: ConnectionId, code: PairingCode) {
        let Some(running) = &self.running else {
            return;
        };
        let shared = Arc::clone(&running.shared);
        let Some((standing, other)) = shared.standing_with(connection) else {
            tracing::trace!("a code for {connection:?}, which does not stand, was dropped");
            return;
        };
        self.runtime.spawn(async move {
            match codes::check(&standing, code, shared.this, other).await {
                Ok(verdict) => shared.outlet.send(Event::CodeChecked {
                    connection,
                    typed: Typed::Here,
                    verdict,
                }),
                Err(error) => {
                    tracing::info!(
                        "the connection to {} is closed, as a code could not be checked on it: {error}",
                        standing.remote_address()
                    );
                    standing.close(CLOSE_UNREADABLE, b"code");
                }
            }
        });
    }

    fn expect_code(&mut self, connection: ConnectionId) {
        self.queue(connection, |standing| {
            standing.expected.notify_one();
            true
        });
    }

    fn send_clipboard(&mut self, connection: ConnectionId, copied: Copied) {
        self.queue(connection, |standing| {
            standing.clipboards.put(copied);
            true
        });
    }

    fn set_pairing(&mut self, connection: ConnectionId, pairing: Pairing) {
        self.queue(connection, |standing| {
            standing.set_pairing(pairing);
            true
        });
    }

    fn check_wifi(&mut self, check: WifiCheck, connections: Vec<ConnectionId>) {
        let Some(running) = &self.running else {
            return;
        };
        let shared = Arc::clone(&running.shared);
        // Listing interfaces and asking the kernel for routes block, if briefly.
        self.runtime.spawn_blocking(move || {
            let paths = connections.into_iter().filter_map(|id| {
                let connection = shared.standing(id)?;
                Some((
                    id,
                    wifi::Path {
                        setup: connection.local_ip(),
                        peer: canonical(connection.remote_address()),
                    },
                ))
            });
            let over_wifi = shared.interfaces.over_wifi(paths);
            shared.outlet.send(Event::WifiChecked { check, over_wifi });
        });
    }

    fn stop(&mut self) {
        let Some(running) = self.running.take() else {
            return;
        };
        // First, so that no task of this computer tells the core about the closes it is about to cause.
        running.shared.outlet.close();
        running.endpoint.close(CLOSE_STOPPED, b"stopped");
        running.listening.stop();
        self.closing = Some(Closing {
            endpoint: running.endpoint,
            listening: running.listening,
        });
    }
}

impl Drop for QuicTransport {
    fn drop(&mut self) {
        self.stop();
        if let Some(closing) = self.closing.take() {
            wait_for_closes(&self.runtime, &closing.endpoint);
        }
    }
}

/// Waits, at most `FAREWELL`, until every connection the endpoint closed is gone, so the closes went out before the
/// runtime may end. Inside the runtime it cannot block, and does not.
fn wait_for_closes(runtime: &Handle, endpoint: &Endpoint) {
    if endpoint.open_connections() == 0 {
        return;
    }
    if Handle::try_current().is_ok() {
        tracing::debug!("dropped inside the runtime, so the closes are not waited for");
        return;
    }
    let waited = runtime.block_on(async {
        // Made inside, because the timer needs the runtime's context.
        tokio::time::timeout(FAREWELL, endpoint.wait_idle()).await
    });
    if waited.is_err() {
        tracing::debug!("the closes were not all out after {FAREWELL:?}");
    }
}

fn transport_config() -> TransportConfig {
    let mut config = TransportConfig::default();
    config
        .keep_alive_interval(Some(KEEP_ALIVE))
        .max_idle_timeout(Some(IdleTimeout::from(VarInt::from_u32(QUIET_LIMIT_MS))))
        .max_concurrent_bidi_streams(VarInt::from_u32(BOTH_WAY_STREAMS))
        .max_concurrent_uni_streams(VarInt::from_u32(BEFORE_TAKEN))
        .stream_receive_window(VarInt::from_u32(UNDER_WAY))
        // Nothing of ours goes in datagrams, and quinn would keep over a megabyte of them for each connection.
        .datagram_receive_buffer_size(None);
    config
}

fn failed<T>(result: Result<T, TlsError>) -> Result<T, Error> {
    result.map_err(|error| Error::Failed(error.to_string()))
}

/// What the tasks of one start share: where events go, the numbers of the connections, the connections that stand, this
/// computer's fingerprint, which goes into each check of a pairing code, and its interfaces.
struct Shared {
    outlet: Outlet,
    next_connection: Arc<AtomicU64>,
    standing: Mutex<HashMap<ConnectionId, Standing>>,
    this: Fingerprint,
    interfaces: wifi::Interfaces,
}

/// Each has one writer, which keeps messages in the order they were sent.
struct Standing {
    connection: Connection,
    /// Who TLS proved at the other end.
    other: Fingerprint,
    outbox: UnboundedSender<Message>,
    clipboards: Arc<streams::Newest>,
    /// Told once for each code the core expects to be typed on the other end. It keeps one that is not used yet.
    expected: Arc<Notify>,
    /// Stream readers follow the pairing on this connection, including when it ends.
    pairing: watch::Sender<Pairing>,
}

impl Standing {
    fn set_pairing(&self, pairing: Pairing) {
        // Streams the other end was allowed before it was unpaired can still come. Their readers leave them unread.
        let streams = if pairing == Pairing::OnDesk {
            ONE_WAY_STREAMS
        } else {
            BEFORE_TAKEN
        };
        self.connection
            .set_max_concurrent_uni_streams(VarInt::from_u32(streams));
        self.pairing.send_replace(pairing);
    }
}

impl Shared {
    fn new(sink: Sink<Event>, next_connection: Arc<AtomicU64>, this: Fingerprint) -> Self {
        Self {
            outlet: Outlet::new(sink),
            next_connection,
            standing: Mutex::new(HashMap::new()),
            this,
            interfaces: wifi::Interfaces::default(),
        }
    }

    fn stand(&self, id: ConnectionId, standing: Standing) {
        self.standing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id, standing);
    }

    fn fall(&self, id: ConnectionId) {
        self.standing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id);
    }

    fn standing(&self, id: ConnectionId) -> Option<Connection> {
        self.standing_with(id).map(|(connection, _)| connection)
    }

    /// A connection that stands, and who is at its other end.
    fn standing_with(&self, id: ConnectionId) -> Option<(Connection, Fingerprint)> {
        self.standing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&id)
            .map(|standing| (standing.connection.clone(), standing.other))
    }

    fn next_connection(&self) -> ConnectionId {
        ConnectionId::new(self.next_connection.fetch_add(1, Ordering::Relaxed))
    }
}

/// The sink, which `stop` can close: after it, a task that is still running sends nothing.
struct Outlet(Mutex<Option<Sink<Event>>>);

impl Outlet {
    fn new(sink: Sink<Event>) -> Self {
        Self(Mutex::new(Some(sink)))
    }

    // The lock is held while sending, so `close` waits for a send in progress and nothing follows it. A poisoned lock
    // still holds a sink that works.
    fn send(&self, event: Event) {
        let sink = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(sink) = sink.as_ref() {
            sink.send(event);
        }
    }

    fn close(&self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

/// Which end started the connection.
enum Side {
    Accepted,
    Dialed(SocketAddr),
}

impl Side {
    fn direction(&self) -> Direction {
        match self {
            Self::Accepted => Direction::Accepted,
            Self::Dialed(_) => Direction::Dialed,
        }
    }
}

/// Takes the connections others dial, as many at once on their way to standing as `handshakes` has places.
async fn accept(endpoint: Endpoint, shared: Arc<Shared>, handshakes: Arc<Semaphore>) {
    while let Some(incoming) = endpoint.accept().await {
        let Ok(handshake) = Arc::clone(&handshakes).try_acquire_owned() else {
            tracing::debug!(
                "a connection from {} was refused: {HANDSHAKES} others are on their way to standing",
                incoming.remote_address()
            );
            incoming.refuse();
            continue;
        };
        let shared = Arc::clone(&shared);
        tokio::spawn(async move {
            match incoming.await {
                Ok(connection) => {
                    let Some(peer) = prove(&connection, &Side::Accepted, &shared) else {
                        return;
                    };
                    drop(handshake);
                    hold(connection, peer, Side::Accepted, &shared).await;
                }
                // A handshake that fails is the other computer's trouble, not something the core acts on.
                Err(error) => tracing::info!("an incoming connection failed: {error}"),
            }
        });
    }
}

async fn dial(endpoint: Endpoint, address: SocketAddr, shared: Arc<Shared>) {
    let connecting = match endpoint.connect(address, SERVER_NAME) {
        Ok(connecting) => connecting,
        Err(error) => return unreachable(&shared, address, &error),
    };
    match tokio::time::timeout(DIAL_PATIENCE, connecting).await {
        Ok(Ok(connection)) => {
            let side = Side::Dialed(address);
            if let Some(peer) = prove(&connection, &side, &shared) {
                hold(connection, peer, side, &shared).await;
            }
        }
        Ok(Err(error)) => unreachable(&shared, address, &error),
        Err(_) => unreachable(
            &shared,
            address,
            &format_args!("no answer within {DIAL_PATIENCE:?}"),
        ),
    }
}

fn unreachable(shared: &Shared, address: SocketAddr, error: &dyn std::fmt::Display) {
    shared.outlet.send(Event::Unreachable {
        address,
        reason: error.to_string(),
    });
}

/// Who is at the other end of a connection whose handshake ended, with a new code for this computer to show there. `None`
/// when that failed, and then the connection is closed.
fn prove(connection: &Connection, side: &Side, shared: &Shared) -> Option<Peer> {
    let dropped = |error: &dyn std::fmt::Display| {
        tracing::info!(
            "a connection from {} was dropped: {error}",
            connection.remote_address()
        );
        drop_connection(connection, side, shared, CLOSE_UNREADABLE, error);
    };
    let proved = peer_of(connection).map_err(|error| dropped(&error)).ok()?;
    let code = pairing::fresh_code()
        .map_err(|error| dropped(&error))
        .ok()?;
    Some(proved.with_code(code))
}

/// Tells the core about a connection that stood, keeps its handle until it ends (quinn closes a connection whose handles
/// are all dropped) and in `Shared::standing` for `close`, tells the core how long it takes there and back every
/// `ROUND_TRIP_EVERY`, and tells the core when it ended. Each direction has one stream for its messages and one for each
/// clipboard.
async fn hold(connection: Connection, peer: Peer, side: Side, shared: &Arc<Shared>) {
    let id = shared.next_connection();
    let address = canonical(connection.remote_address());
    tracing::debug!(
        "connection {id:?} to {address} stands, proven as {:?}",
        peer.fingerprint
    );
    let (outbox, messages) = unbounded_channel();
    let clipboards = Arc::new(streams::Newest::default());
    let expected = Arc::new(Notify::new());
    let (pairing, readers_follow) = watch::channel(Pairing::Unpaired);
    shared.stand(
        id,
        Standing {
            connection: connection.clone(),
            outbox,
            clipboards: Arc::clone(&clipboards),
            expected: Arc::clone(&expected),
            pairing,
            other: peer.fingerprint,
        },
    );
    shared.outlet.send(Event::Connected {
        connection: id,
        peer,
        direction: side.direction(),
        address,
    });
    // After `Connected`, so the core hears of a connection before anything on it.
    tokio::spawn(streams::write_messages(connection.clone(), messages));
    tokio::spawn(streams::write_clipboards(connection.clone(), clipboards));
    tokio::spawn(streams::read_streams(
        connection.clone(),
        id,
        Arc::clone(shared),
        readers_follow,
    ));
    tokio::spawn(codes::answer_checks(
        connection.clone(),
        id,
        peer.code,
        peer.fingerprint,
        expected,
        Arc::clone(shared),
    ));
    // One task does all of it in turn, so a round trip is never told after the close.
    while tokio::time::timeout(ROUND_TRIP_EVERY, connection.closed())
        .await
        .is_err()
    {
        shared.outlet.send(Event::RoundTrip {
            connection: id,
            round_trip: connection.rtt(),
        });
    }
    // Dropping the sender wakes an idle writer of messages so it can exit.
    shared.fall(id);
    shared.outlet.send(Event::Closed { connection: id });
}

/// A connection that never stood: closed, and a dial to it ends as unreachable, so the core stops waiting for it.
fn drop_connection(
    connection: &Connection,
    side: &Side,
    shared: &Shared,
    code: VarInt,
    error: &dyn std::fmt::Display,
) {
    connection.close(code, b"dropped");
    if let Side::Dialed(address) = side {
        unreachable(shared, *address, error);
    }
}

/// Only called on a connection whose handshake ended, when quinn has the key exchange to give.
fn peer_of(connection: &Connection) -> Result<Proved, PeerError> {
    let certificates = connection
        .peer_identity()
        .and_then(|identity| identity.downcast::<Vec<CertificateDer<'static>>>().ok());
    let handshake = connection
        .handshake_data()
        .and_then(|data| data.downcast::<HandshakeData>().ok());
    peer_from(
        certificates.as_deref().map(Vec::as_slice),
        handshake
            .as_deref()
            .map(|data| data.negotiated_key_exchange_group),
        handshake
            .as_deref()
            .and_then(|data| data.protocol.as_deref()),
    )
}

/// An address as the core knows it, the way discovery hands it over, so a connection this computer dialed stands on
/// the address it dialed. A dual-stack socket sees an IPv4 computer as `::ffff:a.b.c.d`; the core knows it as
/// `a.b.c.d`. An IPv6 address carries no flow label, and a scope, the interface it is reached through, only when it is
/// link-local.
pub(crate) fn canonical(address: SocketAddr) -> SocketAddr {
    let SocketAddr::V6(v6) = address else {
        return address;
    };
    if let Some(v4) = v6.ip().to_ipv4_mapped() {
        return SocketAddr::from((v4, v6.port()));
    }
    let scope = if v6.ip().is_unicast_link_local() {
        v6.scope_id()
    } else {
        0
    };
    SocketAddrV6::new(*v6.ip(), v6.port(), 0, scope).into()
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, Ipv6Addr};

    use burrow_app::port::transport::Verdict;
    use tokio::sync::mpsc::UnboundedReceiver;

    use super::*;
    use crate::wire;

    #[test]
    fn an_ipv4_address_seen_through_ipv6_is_written_as_ipv4() {
        let mapped = SocketAddr::new(Ipv4Addr::new(192, 168, 0, 7).to_ipv6_mapped().into(), 24800);
        assert_eq!(
            canonical(mapped),
            SocketAddr::from((Ipv4Addr::new(192, 168, 0, 7), 24800))
        );
        let ipv6 = SocketAddr::from((Ipv6Addr::LOCALHOST, 24800));
        assert_eq!(canonical(ipv6), ipv6);
    }

    #[test]
    fn an_ipv6_address_keeps_only_the_scope_a_link_local_one_needs() {
        let at = |ip: &str, flow, scope| -> SocketAddr {
            SocketAddrV6::new(ip.parse().expect("a test IPv6 address"), 24800, flow, scope).into()
        };
        assert_eq!(canonical(at("fe80::1", 7, 4)), at("fe80::1", 0, 4));
        assert_eq!(canonical(at("fd00::5", 7, 4)), at("fd00::5", 0, 0));
    }

    #[test]
    fn the_tls_settings_suit_quic() {
        let identity = Identity::generate().expect("an identity is made");
        let server = server_config(&identity).expect("server config");
        let client = client_config(&identity).expect("client config");
        assert!(QuicServerConfig::try_from(Arc::new(server)).is_ok());
        assert!(QuicClientConfig::try_from(Arc::new(client)).is_ok());
    }

    /// Long enough for loopback on any machine CI runs on.
    const PATIENCE: Duration = Duration::from_secs(5);

    /// A listener as the transport makes it, and an endpoint to dial it from by hand: a program on the network that is no
    /// Burrow, and sends what it likes.
    struct Loopback {
        listener: Endpoint,
        dialer: Endpoint,
        this: Fingerprint,
    }

    impl Loopback {
        fn new() -> Self {
            let transport =
                QuicTransport::new(Identity::generate().expect("identity"), Handle::current());
            let (server, client) = transport.configs().expect("QUIC settings");
            let local = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
            let listener = Endpoint::server(server, local).expect("listen on loopback");
            let mut dialer = Endpoint::client(local).expect("bind on loopback");
            dialer.set_default_client_config(client);
            Self {
                listener,
                dialer,
                this: transport.identity.fingerprint(),
            }
        }

        fn dial(&self) -> quinn::Connecting {
            let address = self.listener.local_addr().expect("bound");
            self.dialer.connect(address, SERVER_NAME).expect("dial")
        }

        fn shared(&self) -> (Arc<Shared>, UnboundedReceiver<Event>) {
            let (heard, events) = unbounded_channel();
            let sink = Sink::new(move |event| {
                // The test may have ended.
                let _ = heard.send(event);
            });
            let shared = Shared::new(sink, Arc::new(AtomicU64::new(0)), self.this);
            (Arc::new(shared), events)
        }

        /// A connection that stands.
        async fn stand(&self) -> Raw {
            let connecting = self.dial();
            let incoming = self.listener.accept().await.expect("incoming");
            let (shared, mut events) = self.shared();
            let holding = tokio::spawn({
                let shared = Arc::clone(&shared);
                async move {
                    let connection = incoming.await.expect("handshake");
                    let peer = prove(&connection, &Side::Accepted, &shared).expect("proved");
                    hold(connection, peer, Side::Accepted, &shared).await;
                }
            });
            let connection = connecting.await.expect("handshake");
            let Some(Event::Connected {
                connection: id,
                peer,
                ..
            }) = events.recv().await
            else {
                panic!("the connection stands first");
            };
            Raw {
                connection,
                shared,
                id,
                shown: peer.code,
                events,
                holding,
            }
        }
    }

    struct Raw {
        connection: Connection,
        shared: Arc<Shared>,
        id: ConnectionId,
        /// The code the listener shows on it.
        shown: PairingCode,
        events: UnboundedReceiver<Event>,
        holding: tokio::task::JoinHandle<()>,
    }

    impl Raw {
        /// What the core says once the two are paired, or are no longer.
        fn set_pairing(&self, pairing: Pairing) {
            let standing = self.shared.standing.lock().expect("no test panicked");
            standing
                .get(&self.id)
                .expect("it stands")
                .set_pairing(pairing);
        }

        /// What the core says when it shows the code, and after each wrong one it counted.
        fn expect_code(&self) {
            let standing = self.shared.standing.lock().expect("no test panicked");
            let standing = standing.get(&self.id).expect("it stands");
            standing.expected.notify_one();
        }

        /// What was told until the connection ended, without the round trips.
        async fn told_until_closed(mut self) -> Vec<Event> {
            self.connection.close(CLOSE_STOPPED, b"done");
            let mut told = Vec::new();
            while let Some(event) = self.events.recv().await {
                match event {
                    Event::Closed { .. } => break,
                    Event::RoundTrip { .. } => {}
                    event => told.push(event),
                }
            }
            told
        }
    }

    fn on_loopback(test: impl Future<Output = ()>) {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime")
            .block_on(test);
    }

    /// Writes `bytes` until all of it went or nothing more goes. How much went.
    async fn write_until_held_up(stream: &mut quinn::SendStream, bytes: &[u8]) -> usize {
        let mut written = 0;
        while written < bytes.len() {
            let more = stream.write(&bytes[written..]);
            match tokio::time::timeout(Duration::from_millis(500), more).await {
                Ok(count) => written += count.expect("the stream stands"),
                Err(_) => break,
            }
        }
        written
    }

    /// The bytes of a clipboard's stream, for one far larger than what may be on its way at once.
    fn large_clipboard() -> (Copied, Vec<u8>) {
        let copied = Copied::from_text("x".repeat(burrow_domain::CLIPBOARD_LIMIT));
        let (header, body) = wire::clipboard_parts(&copied);
        let mut bytes = vec![wire::CLIPBOARDS];
        bytes.extend_from_slice(&header);
        bytes.extend_from_slice(&body);
        assert!(bytes.len() > 3 * UNDER_WAY as usize);
        (copied, bytes)
    }

    #[test]
    #[ignore = "needs UDP sockets on loopback"]
    fn unknown_duplicate_and_unfinished_streams_close_the_connection() {
        on_loopback(async {
            let loopback = Loopback::new();
            for tags in [&[2][..], &[0, 0], &[1], &[0, 1]] {
                let raw = loopback.stand().await;
                raw.set_pairing(Pairing::OnDesk);
                for tag in tags {
                    let mut stream = raw.connection.open_uni().await.expect("open");
                    stream.write_all(&[*tag]).await.expect("write tag");
                    stream.finish().expect("finish stream");
                }
                let closed = tokio::time::timeout(PATIENCE, raw.connection.closed())
                    .await
                    .expect("protocol error closes the connection");
                assert!(
                    matches!(closed, quinn::ConnectionError::ApplicationClosed(ref close) if close.error_code == CLOSE_UNSPOKEN),
                    "tags {tags:?}: {closed}"
                );
                raw.holding.await.expect("reader ended");
            }
        });
    }

    #[test]
    #[ignore = "needs UDP sockets on loopback"]
    fn before_the_two_are_paired_a_clipboard_is_left_unread_and_keeps_no_message_out() {
        on_loopback(async {
            let mut raw = Loopback::new().stand().await;
            let (copied, bytes) = large_clipboard();

            // Its stream opens first, as when something is copied at the moment the two pair.
            let mut stream = raw.connection.open_uni().await.expect("open");
            let written = write_until_held_up(&mut stream, &bytes).await;
            assert!(written <= UNDER_WAY as usize, "{written} bytes came");

            let opened = tokio::time::timeout(PATIENCE, raw.connection.open_uni()).await;
            let mut messages = opened
                .expect("there is room for the messages")
                .expect("open");
            let mut said = vec![wire::MESSAGES];
            said.extend(wire::frame(&Message::Accepted));
            messages.write_all(&said).await.expect("a message");
            let heard = tokio::time::timeout(PATIENCE, async {
                while !matches!(
                    raw.events.recv().await,
                    Some(Event::Received {
                        message: Message::Accepted,
                        ..
                    })
                ) {}
            });
            heard.await.expect("the message is told");

            // That is all there is room for.
            assert_eq!(raw.connection.max_datagram_size(), None, "no datagrams");
            let another =
                tokio::time::timeout(Duration::from_millis(200), raw.connection.open_uni());
            assert!(another.await.is_err(), "no third stream one way");

            // Once the two are paired the rest comes.
            raw.set_pairing(Pairing::OnDesk);
            stream.write_all(&bytes[written..]).await.expect("the rest");
            stream.finish().expect("finish stream");
            let told = tokio::time::timeout(PATIENCE, async {
                loop {
                    if let Some(Event::ClipboardReceived { copied, .. }) = raw.events.recv().await {
                        break copied;
                    }
                }
            });
            assert_eq!(told.await.expect("the clipboard is told"), copied);
        });
    }

    #[test]
    #[ignore = "needs UDP sockets on loopback"]
    fn a_clipboard_on_its_way_when_the_pairing_ends_is_let_go_of() {
        on_loopback(async {
            let raw = Loopback::new().stand().await;
            raw.set_pairing(Pairing::OnDesk);
            let (_, bytes) = large_clipboard();
            let half = bytes.len() / 2;
            let mut stream = raw.connection.open_uni().await.expect("open");
            // More than may be on its way, so this much was read when it is all written.
            stream.write_all(&bytes[..half]).await.expect("half of it");

            raw.set_pairing(Pairing::Unpaired);

            let stopped = tokio::time::timeout(PATIENCE, stream.stopped()).await;
            assert_eq!(
                stopped
                    .expect("it is stopped")
                    .expect("the connection stands"),
                Some(streams::NOT_TAKEN)
            );
            assert_eq!(raw.told_until_closed().await, []);
        });
    }

    #[test]
    #[ignore = "needs UDP sockets on loopback"]
    fn a_connection_that_finds_no_place_on_its_way_to_standing_is_refused() {
        on_loopback(async {
            let loopback = Loopback::new();
            let (shared, _events) = loopback.shared();
            let places = Arc::new(Semaphore::new(1));
            let accepting = tokio::spawn(accept(
                loopback.listener.clone(),
                shared,
                Arc::clone(&places),
            ));

            let taken = places.try_acquire().expect("the only place");
            let refused = loopback.dial().await.expect_err("no place");
            assert!(
                matches!(refused, quinn::ConnectionError::ConnectionClosed(ref close) if close.error_code == quinn::TransportErrorCode::CONNECTION_REFUSED),
                "{refused}"
            );

            drop(taken);
            loopback.dial().await.expect("there is a place again");
            // It gives the place back once it stands.
            let place = tokio::time::timeout(PATIENCE, places.acquire()).await;
            assert!(place.expect("it stands").is_ok());
            accepting.abort();
        });
    }

    /// The next verdict on the code shown on `raw`, or none when a while passes without.
    async fn verdict(raw: &mut Raw) -> Option<Verdict> {
        let told = async {
            loop {
                if let Event::CodeChecked { typed, verdict, .. } = raw.events.recv().await? {
                    assert_eq!(typed, Typed::There);
                    return Some(verdict);
                }
            }
        };
        tokio::time::timeout(Duration::from_millis(500), told)
            .await
            .ok()
            .flatten()
    }

    /// A program with a connection to each of two computers, and a key of its own, passes on what one sends the other.
    /// It is the other end of both, so both put its fingerprint in, and the right code is wrong on both.
    #[test]
    #[ignore = "needs UDP sockets on loopback"]
    fn the_right_code_passed_on_by_a_computer_in_the_middle_is_wrong_on_both_ends() {
        on_loopback(async {
            // The middle dialed the computer that shows the code, with the key this loopback dials with. The code is typed on
            // another, whose connection leads to the middle too.
            let mut shows = Loopback::new().stand().await;
            shows.expect_code();
            let middle = shows.shared.this;
            let typed_on = Fingerprint::from_sha256([7; 32]);
            let (opened, opening) = pairing::open(shows.shown, typed_on, middle);

            let (mut send, mut receive) = shows.connection.open_bi().await.expect("open");
            send.write_all(&opening).await.expect("passed on");
            let mut answer = [0; pairing::ANSWER];
            receive.read_exact(&mut answer).await.expect("an answer");
            let proofs = opened.proofs(&answer).expect("proofs");
            send.write_all(proofs.typed().as_ref())
                .await
                .expect("passed on");
            send.finish().expect("finish stream");

            assert_eq!(verdict(&mut shows).await, Some(Verdict::Wrong));
            let more = receive.read_to_end(1).await.expect("it ends");
            assert_eq!(more, [], "and it proves nothing about itself");
        });
    }

    #[test]
    #[ignore = "needs UDP sockets on loopback"]
    fn a_check_that_is_left_off_has_no_verdict_and_the_next_one_goes_on() {
        on_loopback(async {
            let mut raw = Loopback::new().stand().await;
            let this = raw.shared.this;
            for sent in [0, 1, pairing::OPENING] {
                raw.expect_code();
                let (_, opening) = pairing::open(raw.shown, this, this);
                let (mut send, _receive) = raw.connection.open_bi().await.expect("open");
                send.write_all(&opening[..sent]).await.expect("a part");
                send.finish().expect("finish stream");
                assert_eq!(verdict(&mut raw).await, None, "after {sent} bytes");
            }

            raw.expect_code();
            let checked = codes::check(&raw.connection, raw.shown, this, this).await;

            assert_eq!(checked.expect("checked"), Verdict::Right);
            assert_eq!(verdict(&mut raw).await, Some(Verdict::Right));
        });
    }

    #[test]
    #[ignore = "needs UDP sockets on loopback"]
    fn what_is_no_check_closes_the_connection() {
        on_loopback(async {
            let raw = Loopback::new().stand().await;
            raw.expect_code();
            let (mut send, _receive) = raw.connection.open_bi().await.expect("open");
            send.write_all(&[0xff; pairing::OPENING])
                .await
                .expect("sent");

            let closed = tokio::time::timeout(PATIENCE, raw.connection.closed())
                .await
                .expect("it closes");

            assert!(
                matches!(closed, quinn::ConnectionError::ApplicationClosed(ref close) if close.error_code == CLOSE_UNSPOKEN),
                "{closed}"
            );
            raw.holding.await.expect("reader ended");
        });
    }

    async fn recv_probes(events: &mut UnboundedReceiver<Event>, count: usize) {
        let mut seen = 0;
        while seen < count {
            match events.recv().await {
                Some(Event::Received {
                    message: Message::Probe(_),
                    ..
                }) => seen += 1,
                Some(_) => {}
                None => panic!("events ended after {seen} messages"),
            }
        }
    }

    #[test]
    #[ignore = "needs UDP sockets on loopback"]
    fn messages_from_an_unpaired_computer_are_paced_and_unpaced_once_paired() {
        on_loopback(async {
            let mut raw = Loopback::new().stand().await;
            let mut stream = raw.connection.open_uni().await.expect("open");
            let mut batch = vec![wire::MESSAGES];
            for number in 0..84_u64 {
                batch.extend(wire::frame(&Message::Probe(number)));
            }
            let started = std::time::Instant::now();
            stream.write_all(&batch).await.expect("write burst");

            // The 64-message burst arrives right away; 20 more after it take about 200 ms at 100/s.
            tokio::time::timeout(PATIENCE, recv_probes(&mut raw.events, 64))
                .await
                .expect("the initial burst arrives");
            tokio::time::timeout(PATIENCE, recv_probes(&mut raw.events, 20))
                .await
                .expect("the paced messages arrive");
            assert!(
                started.elapsed() >= Duration::from_millis(150),
                "unpaired messages arrived too fast: {:?}",
                started.elapsed()
            );

            let mut paired_batch = Vec::new();
            for number in 100..300_u64 {
                paired_batch.extend(wire::frame(&Message::Probe(number)));
            }
            for pairing in [Pairing::Elsewhere, Pairing::OnDesk] {
                raw.set_pairing(pairing);
                let started = std::time::Instant::now();
                stream.write_all(&paired_batch).await.expect("write paired");
                tokio::time::timeout(PATIENCE, recv_probes(&mut raw.events, 200))
                    .await
                    .expect("paired messages arrive");
                assert!(
                    started.elapsed() < Duration::from_millis(500),
                    "messages were paced for {pairing:?}: {:?}",
                    started.elapsed()
                );
            }
        });
    }
}
