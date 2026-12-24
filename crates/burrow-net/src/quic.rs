mod exchange;
mod streams;

use std::collections::HashMap;
use std::net::{SocketAddr, SocketAddrV6};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::transport::{
    ConnectionId, Direction, Error, Event, Message, Transport, WifiCheck,
};
use burrow_domain::{Copied, Fingerprint, PortNumber, PortRange};
use quinn::crypto::rustls::{HandshakeData, QuicClientConfig, QuicServerConfig};
use quinn::{
    ClientConfig, Connection, Endpoint, EndpointConfig, IdleTimeout, ServerConfig, TokioRuntime,
    TransportConfig, VarInt,
};
use rustls::pki_types::CertificateDer;
use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::identity::Identity;
use crate::peer::{PeerError, Proved, peer_from};
use crate::socket;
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
/// The code for a connection whose dialer showed a number that does not keep the promise it made (`crate::pairing`).
const CLOSE_BROKEN_PROMISE: VarInt = VarInt::from_u32(4);
/// The one stream both ways a connection has is the dialer's, for its pairing code; the rest go one way each.
const BOTH_WAY_STREAMS: u32 = 1;
/// One for the messages, one for the clipboard on its way, and room for the next while the one it replaces ends.
const ONE_WAY_STREAMS: u32 = 4;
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
    /// The endpoint `stop` closed, kept so that dropping the transport can wait for those closes to go out.
    closing: Option<Endpoint>,
    /// Kept across starts, so a number is never handed out twice (the port promises it).
    next_connection: Arc<AtomicU64>,
}

struct Running {
    endpoint: Endpoint,
    shared: Arc<Shared>,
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
    fn start(&mut self, ports: PortRange, sink: Sink<Event>) -> Result<PortNumber, Error> {
        self.stop();
        let (server, client) = self.configs()?;
        let (socket, port) = socket::listen(ports)?;
        // The runtime wraps the socket for quinn, which it can only do from inside.
        let _entered = self.runtime.enter();
        let mut endpoint = Endpoint::new(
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
        self.runtime
            .spawn(accept(endpoint.clone(), Arc::clone(&shared)));
        self.running = Some(Running { endpoint, shared });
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

    fn send_clipboard(&mut self, connection: ConnectionId, copied: Copied) {
        self.queue(connection, |standing| {
            standing.clipboards.put(copied);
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
            let over_wifi = wifi::over_wifi(paths);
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
        self.closing = Some(running.endpoint);
    }
}

impl Drop for QuicTransport {
    fn drop(&mut self) {
        self.stop();
        if let Some(endpoint) = self.closing.take() {
            wait_for_closes(&self.runtime, &endpoint);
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
        .max_concurrent_uni_streams(VarInt::from_u32(ONE_WAY_STREAMS))
        .stream_receive_window(VarInt::from_u32(UNDER_WAY));
    config
}

fn failed<T>(result: Result<T, TlsError>) -> Result<T, Error> {
    result.map_err(|error| Error::Failed(error.to_string()))
}

/// What the tasks of one start share: where events go, the numbers of the connections, the connections that stand, and
/// this computer's fingerprint, which each pairing code is made from.
struct Shared {
    outlet: Outlet,
    next_connection: Arc<AtomicU64>,
    standing: Mutex<HashMap<ConnectionId, Standing>>,
    this: Fingerprint,
}

/// Each has one writer, which keeps messages in the order they were sent.
struct Standing {
    connection: Connection,
    outbox: UnboundedSender<Message>,
    clipboards: Arc<streams::Newest>,
}

impl Shared {
    fn new(sink: Sink<Event>, next_connection: Arc<AtomicU64>, this: Fingerprint) -> Self {
        Self {
            outlet: Outlet::new(sink),
            next_connection,
            standing: Mutex::new(HashMap::new()),
            this,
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
        self.standing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&id)
            .map(|standing| standing.connection.clone())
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

async fn accept(endpoint: Endpoint, shared: Arc<Shared>) {
    while let Some(incoming) = endpoint.accept().await {
        let shared = Arc::clone(&shared);
        tokio::spawn(async move {
            match incoming.await {
                Ok(connection) => hold(connection, Side::Accepted, &shared).await,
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
        Ok(Ok(connection)) => hold(connection, Side::Dialed(address), &shared).await,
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

/// Works out the connection's pairing code, tells the core about a connection that stood, keeps its handle until it
/// ends (quinn closes a connection whose handles are all dropped) and in `Shared::standing` for `close`, tells the core
/// how long it takes there and back every `ROUND_TRIP_EVERY`, and tells the core when it ended. Each direction has one
/// stream for its messages and one for each clipboard.
async fn hold(connection: Connection, side: Side, shared: &Arc<Shared>) {
    let proved = match peer_of(&connection) {
        Ok(proved) => proved,
        Err(error) => {
            tracing::info!(
                "a connection from {} was dropped: {error}",
                connection.remote_address()
            );
            return drop_connection(&connection, &side, shared, CLOSE_UNREADABLE, &error);
        }
    };
    let peer = match exchange::exchange(&connection, &side, shared.this, proved.fingerprint).await {
        Ok(code) => proved.with_code(code),
        Err(error @ exchange::ExchangeError::BrokenPromise) => {
            tracing::warn!(
                "a connection from {} was dropped: {error}",
                connection.remote_address()
            );
            return drop_connection(&connection, &side, shared, CLOSE_BROKEN_PROMISE, &error);
        }
        Err(error) => {
            tracing::info!(
                "a connection from {} was dropped: {error}",
                connection.remote_address()
            );
            return drop_connection(&connection, &side, shared, CLOSE_UNREADABLE, &error);
        }
    };
    let id = shared.next_connection();
    let address = canonical(connection.remote_address());
    tracing::debug!(
        "connection {id:?} to {address} stands, proven as {:?}",
        peer.fingerprint
    );
    let (outbox, messages) = unbounded_channel();
    let clipboards = Arc::new(streams::Newest::default());
    shared.stand(
        id,
        Standing {
            connection: connection.clone(),
            outbox,
            clipboards: Arc::clone(&clipboards),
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
fn canonical(address: SocketAddr) -> SocketAddr {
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

    use super::*;
    use crate::pairing::{self, Nonce};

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

    #[test]
    #[ignore = "needs UDP sockets on loopback"]
    fn unknown_duplicate_and_unfinished_streams_close_the_connection() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        runtime.block_on(async {
            let transport = QuicTransport::new(Identity::generate().expect("identity"), Handle::current());
            let (server, client) = transport.configs().expect("QUIC settings");
            let local = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
            let listener = Endpoint::server(server, local).expect("listen on loopback");
            let mut sender = Endpoint::client(local).expect("bind on loopback");
            sender.set_default_client_config(client);
            let this = transport.identity.fingerprint();
            for tags in [&[2][..], &[0, 0], &[1], &[0, 1]] {
                let address = listener.local_addr().expect("bound");
                let connecting = sender.connect(address, SERVER_NAME).expect("dial");
                let shared = Arc::new(Shared::new(Sink::new(|_| {}), Arc::new(AtomicU64::new(0)), this));
                let incoming = listener.accept().await.expect("incoming");
                let holding = tokio::spawn(async move {
                    hold(incoming.await.expect("handshake"), Side::Accepted, &shared).await;
                });
                let connection = connecting.await.expect("handshake");
                exchange::exchange(&connection, &Side::Dialed(address), this, this).await.expect("a pairing code");
                for tag in tags {
                    let mut stream = connection.open_uni().await.expect("open");
                    stream.write_all(&[*tag]).await.expect("write tag");
                    stream.finish().expect("finish stream");
                }
                let closed = tokio::time::timeout(Duration::from_secs(5), connection.closed()).await.expect("protocol error closes the connection");
                assert!(matches!(closed, quinn::ConnectionError::ApplicationClosed(ref close) if close.error_code == CLOSE_UNSPOKEN), "tags {tags:?}: {closed}");
                holding.await.expect("reader ended");
            }
        });
    }

    #[test]
    #[ignore = "needs UDP sockets on loopback"]
    fn a_dialer_whose_number_breaks_its_promise_is_closed_and_never_stands() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        runtime.block_on(async {
            let transport = QuicTransport::new(Identity::generate().expect("identity"), Handle::current());
            let (server, client) = transport.configs().expect("QUIC settings");
            let local = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
            let listener = Endpoint::server(server, local).expect("listen on loopback");
            let mut sender = Endpoint::client(local).expect("bind on loopback");
            sender.set_default_client_config(client);
            let connecting = sender.connect(listener.local_addr().expect("bound"), SERVER_NAME).expect("dial");
            let (heard, ears) = std::sync::mpsc::channel();
            let sink = Sink::new(move |event| heard.send(event).expect("the test listens"));
            let shared = Arc::new(Shared::new(sink, Arc::new(AtomicU64::new(0)), transport.identity.fingerprint()));
            let incoming = listener.accept().await.expect("incoming");
            let holding = tokio::spawn(async move {
                hold(incoming.await.expect("handshake"), Side::Accepted, &shared).await;
            });
            let connection = connecting.await.expect("handshake");

            let (mut send, mut receive) = connection.open_bi().await.expect("open");
            let promised = Nonce::fresh().expect("random");
            send.write_all(promised.promise().as_bytes()).await.expect("promise");
            let mut theirs = [0; pairing::LENGTH];
            receive.read_exact(&mut theirs).await.expect("their number");
            send.write_all(Nonce::fresh().expect("random").as_bytes()).await.expect("another number");
            send.finish().expect("finish stream");

            let closed = tokio::time::timeout(Duration::from_secs(5), connection.closed()).await.expect("a broken promise closes the connection");
            assert!(matches!(closed, quinn::ConnectionError::ApplicationClosed(ref close) if close.error_code == CLOSE_BROKEN_PROMISE), "{closed}");
            holding.await.expect("holding ended");
            assert!(ears.try_iter().all(|event| !matches!(event, Event::Connected { .. })), "the core never hears of it");
        });
    }
}
