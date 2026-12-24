use std::collections::VecDeque;
use std::net::SocketAddr;
use std::time::Duration;

use burrow_domain::{
    CertificateDigest, ComputerId, Fingerprint, InputStatus, RemoteDesktopStatus, Timestamp,
};

use crate::port::transport::{ConnectionId, Direction, KeyExchange, Peer};
use crate::snapshot::{CertificateThere, Connection, RemoteDesktopThere};

/// How many round trips a connection keeps: the draft's graph has this many columns.
const ROUND_TRIPS_KEPT: usize = 40;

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
    /// What was measured on it, the oldest first, at most `ROUND_TRIPS_KEPT`.
    pub(crate) round_trips: VecDeque<Duration>,
    /// Each trusts the other: the user vouched for the other computer here (`pairing::waits`), and it said on this
    /// connection that it trusts this one, with `Message::Pair` when it arranges the two and with `Message::Accepted`
    /// when this one does.
    pub(crate) paired: bool,
    /// What the other computer said of its mouse and keyboard on this connection.
    pub(crate) input: InputStatus,
    /// And of Remote Desktop to it.
    pub(crate) remote_desktop: RemoteDesktopThere,
    /// And of the certificate that Remote Desktop shows, once it was asked.
    pub(crate) remote_desktop_certificate: CertificateThere,
    /// The transport was told to take the clipboards of the other end.
    pub(crate) takes_clipboards: bool,
}

/// A kept connection that is over: who was at the other end, and when it stood.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Ended {
    pub(crate) id: ConnectionId,
    pub(crate) fingerprint: Fingerprint,
    pub(crate) since: Timestamp,
    /// The two were paired on it.
    pub(crate) paired: bool,
}

/// What a connection that stood came to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Arrival {
    /// The first to its computer: kept.
    Kept,
    /// Kept, and the one that stood to its computer is over. To be closed.
    Replaces(Ended),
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
    /// without asking each other. Of two that the same one dialed the later is kept: it dials only a computer it has no
    /// connection to, so the earlier is over there, though nothing says so on the other end until it was quiet for a
    /// while. Burrow died, or the network went away.
    ///
    /// Nothing said on the one before holds on the new one, since the other computer may have been opened again in
    /// between: both say it again (`pairing::greet`).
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
        let is_dialed_anew = standing.direction == kept.direction;
        if is_dialed_anew || is_preferred(this, &standing) {
            let replaced = self.standing.remove(at);
            self.standing.push(standing);
            Arrival::Replaces(replaced.ended())
        } else {
            Arrival::Surplus
        }
    }

    /// Whether a connection stands to the computer whose fingerprint is `computer`'s id.
    pub(crate) fn is_connected_to(&self, computer: &ComputerId) -> bool {
        self.standing
            .iter()
            .any(|kept| computer.is_fingerprint(kept.peer.fingerprint))
    }

    /// Those that stand, in the order they stood.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &Standing> {
        self.standing.iter()
    }

    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = &mut Standing> {
        self.standing.iter_mut()
    }

    pub(crate) fn peers(&self) -> impl Iterator<Item = (ConnectionId, Fingerprint)> + '_ {
        self.standing
            .iter()
            .map(|kept| (kept.id, kept.peer.fingerprint))
    }

    /// The connection that stands to the computer with this fingerprint.
    pub(crate) fn connection_to(&self, fingerprint: Fingerprint) -> Option<ConnectionId> {
        self.standing
            .iter()
            .find(|kept| kept.peer.fingerprint == fingerprint)
            .map(|kept| kept.id)
    }

    /// Who is at the other end of a connection, or None for one that is not standing.
    pub(crate) fn fingerprint_on(&self, connection: ConnectionId) -> Option<Fingerprint> {
        self.standing
            .iter()
            .find(|kept| kept.id == connection)
            .map(|kept| kept.peer.fingerprint)
    }

    /// The fingerprint of `computer` when a connection stands to it.
    pub(crate) fn fingerprint_of(&self, computer: &ComputerId) -> Option<Fingerprint> {
        self.standing_to(computer).map(|kept| kept.peer.fingerprint)
    }

    /// The connection that stands to `computer`.
    pub(crate) fn standing_to(&self, computer: &ComputerId) -> Option<&Standing> {
        self.standing
            .iter()
            .find(|kept| computer.is_fingerprint(kept.peer.fingerprint))
    }

    pub(crate) fn controllable(&self, computer: &ComputerId) -> Option<Fingerprint> {
        self.standing_to(computer)
            .filter(|kept| kept.paired && kept.input.controllable())
            .map(|kept| kept.peer.fingerprint)
    }

    pub(crate) fn report_input(&mut self, connection: ConnectionId, input: InputStatus) -> bool {
        self.paired_on(connection)
            .is_some_and(|kept| std::mem::replace(&mut kept.input, input) != input)
    }

    /// Notes what a paired computer says of Remote Desktop to it. Whether that is news: while it is being turned on
    /// there, only the answer to that is.
    pub(crate) fn report_remote_desktop(
        &mut self,
        connection: ConnectionId,
        status: RemoteDesktopStatus,
    ) -> bool {
        let said = RemoteDesktopThere::Said(status);
        self.paired_on(connection)
            .filter(|kept| kept.remote_desktop != RemoteDesktopThere::TurningOn)
            .is_some_and(|kept| std::mem::replace(&mut kept.remote_desktop, said) != said)
    }

    /// Notes that `computer` is asked to turn Remote Desktop on, which only a paired one that said it is off can be.
    /// The connection to ask it on.
    pub(crate) fn turn_on_remote_desktop(&mut self, computer: &ComputerId) -> Option<ConnectionId> {
        let kept = self.standing.iter_mut().find(|kept| {
            kept.paired
                && computer.is_fingerprint(kept.peer.fingerprint)
                && kept.remote_desktop == RemoteDesktopThere::Said(RemoteDesktopStatus::Off)
        })?;
        kept.remote_desktop = RemoteDesktopThere::TurningOn;
        Some(kept.id)
    }

    /// Notes the answer to `turn_on_remote_desktop`, and who gave it; none for an answer nobody waits for.
    pub(crate) fn remote_desktop_answered(
        &mut self,
        connection: ConnectionId,
        status: RemoteDesktopStatus,
    ) -> Option<Fingerprint> {
        let kept = self
            .paired_on(connection)
            .filter(|kept| kept.remote_desktop == RemoteDesktopThere::TurningOn)?;
        kept.remote_desktop = RemoteDesktopThere::Said(status);
        Some(kept.peer.fingerprint)
    }

    /// Notes that `computer` is asked for the certificate of its Remote Desktop, which only a paired one that said it is
    /// on can be. The connection to ask it on; none while an answer is still to come.
    pub(crate) fn open_remote_desktop(&mut self, computer: &ComputerId) -> Option<ConnectionId> {
        let kept = self.standing.iter_mut().find(|kept| {
            kept.paired
                && computer.is_fingerprint(kept.peer.fingerprint)
                && kept.remote_desktop == RemoteDesktopThere::Said(RemoteDesktopStatus::On)
                && kept.remote_desktop_certificate != CertificateThere::Asked
        })?;
        kept.remote_desktop_certificate = CertificateThere::Asked;
        Some(kept.id)
    }

    /// Notes the answer to `open_remote_desktop`, and who gave it; none for an answer nobody waits for.
    pub(crate) fn remote_desktop_shown(
        &mut self,
        connection: ConnectionId,
        certificate: Option<CertificateDigest>,
    ) -> Option<Fingerprint> {
        let kept = self
            .paired_on(connection)
            .filter(|kept| kept.remote_desktop_certificate == CertificateThere::Asked)?;
        kept.remote_desktop_certificate = CertificateThere::Said(certificate);
        Some(kept.peer.fingerprint)
    }

    /// The connection, when the two are paired on it: only then is what the other computer says of itself taken.
    fn paired_on(&mut self, connection: ConnectionId) -> Option<&mut Standing> {
        self.standing
            .iter_mut()
            .find(|kept| kept.id == connection && kept.paired)
    }

    /// Whether the two are paired on the connection that stands to the computer with this fingerprint.
    pub(crate) fn is_paired(&self, fingerprint: Fingerprint) -> bool {
        self.standing
            .iter()
            .any(|kept| kept.peer.fingerprint == fingerprint && kept.paired)
    }

    /// Notes that the two are paired on the connection to the computer with this fingerprint. Whether they were not
    /// before.
    pub(crate) fn pair(&mut self, fingerprint: Fingerprint) -> bool {
        self.standing
            .iter_mut()
            .find(|kept| kept.peer.fingerprint == fingerprint)
            .is_some_and(|kept| !std::mem::replace(&mut kept.paired, true))
    }

    /// Notes that the two are no longer paired on the connection to the computer with this fingerprint.
    pub(crate) fn unpair(&mut self, fingerprint: Fingerprint) {
        if let Some(kept) = self
            .standing
            .iter_mut()
            .find(|kept| kept.peer.fingerprint == fingerprint)
        {
            kept.paired = false;
            kept.input = InputStatus::Checking;
            kept.remote_desktop = RemoteDesktopThere::NotSaid;
            kept.remote_desktop_certificate = CertificateThere::NotAsked;
        }
    }

    /// Keeps a round trip measured on a connection, dropping the oldest past `ROUND_TRIPS_KEPT`. Returns who is at its
    /// other end, or None for a connection that is not standing.
    pub(crate) fn measured(
        &mut self,
        connection: ConnectionId,
        round_trip: Duration,
    ) -> Option<Fingerprint> {
        let kept = self
            .standing
            .iter_mut()
            .find(|kept| kept.id == connection)?;
        if kept.round_trips.len() == ROUND_TRIPS_KEPT {
            kept.round_trips.pop_front();
        }
        kept.round_trips.push_back(round_trip);
        Some(kept.peer.fingerprint)
    }

    /// The round trips measured on the connection to `computer`, the oldest first. Empty when none stands to it.
    pub(crate) fn round_trips_to(&self, computer: &ComputerId) -> Vec<Duration> {
        self.standing
            .iter()
            .find(|kept| computer.is_fingerprint(kept.peer.fingerprint))
            .map_or_else(Vec::new, |kept| kept.round_trips.iter().copied().collect())
    }

    /// Forgets a connection that closed. Returns who was at its other end when it was one that was kept.
    pub(crate) fn close(&mut self, id: ConnectionId) -> Option<Ended> {
        let at = self.standing.iter().position(|kept| kept.id == id)?;
        Some(self.standing.remove(at).ended())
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
                input: kept.input,
                remote_desktop: kept.remote_desktop,
                remote_desktop_certificate: kept.remote_desktop_certificate,
            })
            .collect()
    }
}

impl Standing {
    fn ended(&self) -> Ended {
        Ended {
            id: self.id,
            fingerprint: self.peer.fingerprint,
            since: self.since,
            paired: self.paired,
        }
    }
}

/// The smaller fingerprint's dial is the one to keep.
fn is_preferred(this: Fingerprint, standing: &Standing) -> bool {
    let this_dialed_it = standing.direction == Direction::Dialed;
    (this < standing.peer.fingerprint) == this_dialed_it
}
