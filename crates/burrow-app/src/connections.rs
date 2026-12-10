use std::net::SocketAddr;

use burrow_domain::{ComputerId, Fingerprint, Timestamp};

use crate::port::transport::{ConnectionId, Direction, KeyExchange, Peer};
use crate::snapshot::Connection;

/// The connections that stand, at most one to each computer.
pub(crate) struct Connections {
    /// In the order they stood.
    standing: Vec<Standing>,
}

pub(crate) struct Standing {
    pub(crate) id: ConnectionId,
    pub(crate) peer: Peer,
    pub(crate) direction: Direction,
    pub(crate) address: SocketAddr,
    /// When it stood.
    pub(crate) since: Timestamp,
}

/// A kept connection that closed: who was at the other end, and when it stood.
pub(crate) struct Ended {
    pub(crate) fingerprint: Fingerprint,
    pub(crate) since: Timestamp,
}

/// What a connection that stood came to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Arrival {
    /// The first to its computer: kept.
    Kept,
    /// Kept, and the one it replaces is to be closed.
    Replaces(ConnectionId),
    /// Not kept: one to the same computer stays, or it leads back to this computer. To be closed.
    Surplus,
}

impl Connections {
    pub(crate) fn new() -> Self {
        Self {
            standing: Vec::new(),
        }
    }

    /// Of two connections to one computer, both computers keep the one the smaller fingerprint dialed, so they agree
    /// without asking each other. Two that are alike in that keep the first to stand.
    pub(crate) fn arrive(&mut self, this: Fingerprint, standing: Standing) -> Arrival {
        let other = standing.peer.fingerprint;
        if other == this {
            return Arrival::Surplus;
        }
        let Some(at) = self
            .standing
            .iter()
            .position(|kept| kept.peer.fingerprint == other)
        else {
            self.standing.push(standing);
            return Arrival::Kept;
        };
        let kept = &self.standing[at];
        if is_preferred(this, &standing) && !is_preferred(this, kept) {
            let replaced = self.standing.remove(at).id;
            self.standing.push(standing);
            Arrival::Replaces(replaced)
        } else {
            Arrival::Surplus
        }
    }

    /// Whether a connection stands to the computer whose fingerprint is `computer`'s id.
    pub(crate) fn is_connected_to(&self, computer: &ComputerId) -> bool {
        self.standing
            .iter()
            .any(|kept| ComputerId::from_fingerprint(kept.peer.fingerprint) == *computer)
    }

    /// Forgets a connection that closed. Returns who was at its other end when it was one that was kept.
    pub(crate) fn close(&mut self, id: ConnectionId) -> Option<Ended> {
        let at = self.standing.iter().position(|kept| kept.id == id)?;
        let closed = self.standing.remove(at);
        Some(Ended {
            fingerprint: closed.peer.fingerprint,
            since: closed.since,
        })
    }

    /// How the standing connections agreed their keys, as weak as the weakest: one that fell back to classic makes it
    /// classic, so the fall is seen (`PLAN.md` §1). None while no connection stands.
    pub(crate) fn weakest_key_exchange(&self) -> Option<KeyExchange> {
        let exchanges = || self.standing.iter().map(|kept| kept.peer.key_exchange);
        if exchanges().any(|exchange| exchange == KeyExchange::Classic) {
            Some(KeyExchange::Classic)
        } else {
            exchanges().next()
        }
    }

    pub(crate) fn snapshot(&self) -> Vec<Connection> {
        self.standing
            .iter()
            .map(|kept| Connection {
                peer: kept.peer,
                address: kept.address,
            })
            .collect()
    }
}

/// The smaller fingerprint's dial is the one to keep.
fn is_preferred(this: Fingerprint, standing: &Standing) -> bool {
    let this_dialed_it = standing.direction == Direction::Dialed;
    (this < standing.peer.fingerprint) == this_dialed_it
}
