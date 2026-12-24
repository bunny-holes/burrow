//! Short ways to make test values.

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use burrow_app::Msg;
use burrow_app::port::transport::{ConnectionId, Message, Typed, Verdict};
use burrow_domain::{
    Computer, ComputerId, ComputerName, Fingerprint, Nearby, OnShelf, Os, PairingCode, PortNumber,
    Standing, Timestamp,
};

pub fn id(text: &str) -> ComputerId {
    ComputerId::from_claim(text).expect("a test id is letters, digits and dashes")
}

pub fn computer(key: &str, name: &str) -> Computer {
    Computer {
        id: id(key),
        name: ComputerName::from_claim(name).expect("a test name has letters"),
        os: Os::Mac,
    }
}

/// A port for a test; never 0.
pub fn port(number: u16) -> PortNumber {
    PortNumber::new(number).expect("a test port is not 0")
}

/// A computer heard nearby on one LAN address. Its port is the last of the automatic range, so nobody listens there
/// on a test `Wire`: the core does not end up dialing itself.
pub fn nearby(key: &str, name: &str) -> Nearby {
    Nearby {
        computer: computer(key, name),
        addresses: vec![SocketAddr::from((Ipv4Addr::new(192, 168, 0, 40), 24809))],
    }
}

/// A computer heard nearby and waiting on the shelf.
pub fn waiting(key: &str, name: &str) -> OnShelf {
    OnShelf {
        nearby: nearby(key, name),
        standing: Standing::New,
    }
}

/// A computer heard nearby and placed on the desk.
pub fn placed(key: &str, name: &str) -> OnShelf {
    OnShelf {
        nearby: nearby(key, name),
        standing: Standing::Placed,
    }
}

/// A computer on the shelf that the user ignored.
pub fn ignored(key: &str, name: &str) -> OnShelf {
    OnShelf {
        nearby: nearby(key, name),
        standing: Standing::Ignored,
    }
}

/// A computer whose id is its fingerprint `fingerprint(n)` in hex: the TLS-proved fingerprint and the id heard nearby
/// are the same.
pub fn computer_with_fingerprint(n: u8, name: &str) -> Computer {
    Computer {
        id: ComputerId::from_fingerprint(fingerprint(n)),
        name: ComputerName::from_claim(name).expect("a test name has letters"),
        os: Os::Mac,
    }
}

/// A fingerprint whose order follows `n`.
pub fn fingerprint(n: u8) -> Fingerprint {
    Fingerprint::from_sha256([n; 32])
}

/// The code `number` stands for, below a million: what both ends of a test connection read.
pub fn pairing_code(number: u32) -> PairingCode {
    PairingCode::from_random(number.to_be_bytes())
}

/// The code this computer shows was typed on the computer at the other end of `connection`, which is trusted from then
/// on.
pub fn code_typed_there(connection: ConnectionId) -> Msg {
    Msg::CodeChecked {
        connection,
        typed: Typed::There,
        verdict: Verdict::Right,
    }
}

/// What a computer on this desk answers on `connection` once it trusts this one: from then on the two are paired there,
/// when this one trusts it too.
pub fn accepted_on(connection: ConnectionId) -> Msg {
    Msg::Received {
        connection,
        message: Message::Accepted,
    }
}

/// The moment `secs` seconds after the clock started.
pub fn at(secs: u64) -> Timestamp {
    Timestamp::from_start(Duration::from_secs(secs))
}

/// The start of a PNG of this size, which is all Burrow reads of one on its way: no decoder opens it.
pub fn png(width: u32, height: u32) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend(width.to_be_bytes());
    png.extend(height.to_be_bytes());
    png
}
