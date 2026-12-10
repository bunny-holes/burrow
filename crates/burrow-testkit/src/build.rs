//! Short ways to make test values.

use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use burrow_domain::{
    Computer, ComputerId, ComputerName, Fingerprint, Nearby, OnShelf, Os, PortNumber, Standing,
    Timestamp,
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
        addresses: vec![IpAddr::V4(Ipv4Addr::new(192, 168, 0, 40))],
        port: port(24809),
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

/// The moment `secs` seconds after the clock started.
pub fn at(secs: u64) -> Timestamp {
    Timestamp::from_start(Duration::from_secs(secs))
}
