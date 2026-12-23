//! Handshakes between two rustls connections that hand each other bytes in memory: no socket, no thread, no wait.

use std::fmt::Write as _;
use std::sync::Arc;

use aws_lc_rs::digest;
use burrow_app::port::transport::KeyExchange;
use burrow_domain::Fingerprint;
use rcgen::{KeyPair, PublicKeyData};
use rustls::pki_types::ServerName;
use rustls::{
    ClientConfig, ClientConnection, CommonState, Connection, ServerConfig, ServerConnection,
};

use crate::identity::Identity;
use crate::peer::{PeerError, Proved, peer_from};
use crate::tls::{ALPN, client_builder, client_config, kx_groups, provider, server_config};

struct Ended {
    client: Connection,
    server: Connection,
}

fn handshake(client: ClientConfig, server: ServerConfig) -> Result<Ended, rustls::Error> {
    let name = ServerName::try_from("burrow").expect("\"burrow\" is a valid name");
    let client = ClientConnection::new(Arc::new(client), name).expect("a client connection starts");
    let server = ServerConnection::new(Arc::new(server)).expect("a server connection starts");
    let mut ended = Ended {
        client: client.into(),
        server: server.into(),
    };
    while ended.client.is_handshaking() || ended.server.is_handshaking() {
        let moved = hand_over(&mut ended.client, &mut ended.server)?
            + hand_over(&mut ended.server, &mut ended.client)?;
        assert!(moved > 0, "the handshake stopped with nothing left to send");
    }
    Ok(ended)
}

/// Moves everything `from` wants to send into `to`; how many bytes went.
fn hand_over(from: &mut Connection, to: &mut Connection) -> Result<usize, rustls::Error> {
    let mut wire = Vec::new();
    while from.wants_write() {
        from.write_tls(&mut wire).expect("a Vec takes every write");
    }
    let moved = wire.len();
    let mut rest = wire.as_slice();
    while !rest.is_empty() {
        to.read_tls(&mut rest).expect("a slice reads");
        to.process_new_packets()?;
    }
    Ok(moved)
}

fn identity() -> Identity {
    Identity::generate().expect("an identity is made")
}

fn sha256_of(bytes: &[u8]) -> Fingerprint {
    let digest = digest::digest(&digest::SHA256, bytes);
    Fingerprint::from_sha256(digest.as_ref().try_into().expect("SHA-256 is 32 bytes"))
}

fn peer_of(connection: &CommonState) -> Result<Proved, PeerError> {
    peer_from(
        connection.peer_certificates(),
        connection
            .negotiated_key_exchange_group()
            .map(rustls::crypto::SupportedKxGroup::name),
        connection.alpn_protocol(),
    )
}

fn both_peers(ended: &Ended) -> (Proved, Proved) {
    (
        peer_of(&ended.client).expect("the client knows its peer"),
        peer_of(&ended.server).expect("the server knows its peer"),
    )
}

#[test]
fn a_fingerprint_is_the_sha256_of_the_public_key() {
    let identity = identity();
    let key_pair = KeyPair::try_from(&identity.key).expect("the key reads back");
    assert_eq!(
        identity.fingerprint(),
        sha256_of(&key_pair.subject_public_key_info())
    );
}

#[test]
fn two_computers_learn_each_others_fingerprint() {
    let (ours, theirs) = (identity(), identity());
    let ended = handshake(
        client_config(&ours).expect("client config"),
        server_config(&theirs).expect("server config"),
    )
    .expect("the handshake ends");
    let (seen_by_client, seen_by_server) = both_peers(&ended);
    assert_eq!(seen_by_client.fingerprint, theirs.fingerprint());
    assert_eq!(seen_by_server.fingerprint, ours.fingerprint());
}

#[test]
fn the_keys_are_agreed_post_quantum() {
    let (ours, theirs) = (identity(), identity());
    let ended = handshake(
        client_config(&ours).expect("client config"),
        server_config(&theirs).expect("server config"),
    )
    .expect("the handshake ends");
    let (seen_by_client, seen_by_server) = both_peers(&ended);
    assert_eq!(seen_by_client.key_exchange, KeyExchange::PostQuantum);
    assert_eq!(seen_by_server.key_exchange, KeyExchange::PostQuantum);
}

#[test]
fn a_computer_without_post_quantum_is_marked_classic() {
    let (ours, theirs) = (identity(), identity());
    let classic = provider(vec![rustls::crypto::aws_lc_rs::kx_group::X25519]);
    let mut client = client_builder(classic)
        .expect("client builder")
        .with_client_auth_cert(vec![ours.certificate.clone()], ours.key.clone_key().into())
        .expect("client certificate");
    client.alpn_protocols = vec![ALPN.to_vec()];
    let ended = handshake(client, server_config(&theirs).expect("server config"))
        .expect("the handshake ends");
    let (seen_by_client, seen_by_server) = both_peers(&ended);
    assert_eq!(seen_by_client.key_exchange, KeyExchange::Classic);
    assert_eq!(seen_by_server.key_exchange, KeyExchange::Classic);
}

#[test]
fn an_older_protocol_does_not_connect() {
    assert_eq!(ALPN, b"burrow/11");
    // 1 had no stream tags, 2 no keep-alive, 3 no pairing code, 4 evdev keys, 5 no taken cell, 6 no probes, 7 no
    // gestures, 8 no place along the edge and 9 no Remote Desktop.
    for older in [
        b"burrow/1",
        b"burrow/2",
        b"burrow/3",
        b"burrow/4",
        b"burrow/5",
        b"burrow/6",
        b"burrow/7",
        b"burrow/8",
        b"burrow/9",
    ] {
        let (ours, theirs) = (identity(), identity());
        let mut client = client_config(&ours).expect("client config");
        client.alpn_protocols = vec![older.to_vec()];
        let result = handshake(client, server_config(&theirs).expect("server config"));
        assert!(result.is_err());
    }
}

#[test]
fn a_computer_without_a_certificate_is_refused() {
    let theirs = identity();
    let client = client_builder(provider(kx_groups()))
        .expect("client builder")
        .with_no_client_auth();
    let result = handshake(client, server_config(&theirs).expect("server config"));
    assert!(result.is_err());
}

#[test]
fn a_certificate_with_another_computers_key_is_refused() {
    let (real, other) = (identity(), identity());
    let forged = Identity {
        certificate: real.certificate.clone(),
        key: other.key.clone_key(),
        fingerprint: real.fingerprint(),
    };
    assert!(server_config(&forged).is_err());
    assert!(client_config(&forged).is_err());
}

#[test]
fn an_identity_does_not_print_its_key() {
    let identity = identity();
    let printed = format!("{identity:?}");
    let secret = &identity.key.secret_pkcs8_der()[identity.key.secret_pkcs8_der().len() - 16..];
    let hex = secret.iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").expect("a String takes every write");
        hex
    });
    let decimal = secret
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    assert!(!printed.contains(&hex));
    assert!(!printed.contains(&decimal));
    assert!(printed.contains(&format!("{:?}", identity.fingerprint())));
}
