use std::collections::VecDeque;
use std::net::SocketAddr;
use std::time::Duration;

use burrow_domain::{ComputerId, Desk, Timestamp};

/// How long a computer nearby that answered at none of its addresses, or whose connection closed right after it stood, is
/// left alone before it is dialed again.
pub(crate) const PAUSE_NEARBY: Duration = Duration::from_secs(10);

/// The computers being dialed, each at one address at a time.
///
/// Of two connections dialed from the same side the later to stand is kept, but two dialed at once may stand in a
/// different order on the two computers. Each would then keep another one and close the one the other kept, and both
/// would be lost. With one address at a time, two dialed from the same side never stand together there.
pub(crate) struct Dialing {
    dials: Vec<Dial>,
    /// The computers left alone for now.
    paused: Vec<Paused>,
    /// How long that is.
    pause: Duration,
}

struct Dial {
    computer: ComputerId,
    /// Dialed now.
    at: SocketAddr,
    /// Dialed before it, and no Burrow answered.
    missed: Vec<SocketAddr>,
    /// Still to try, in order.
    rest: VecDeque<SocketAddr>,
}

struct Paused {
    computer: ComputerId,
    /// When it may be dialed again.
    again: Timestamp,
}

impl Dialing {
    /// Nobody is being dialed. One that does not answer is left alone for `pause`.
    pub(crate) fn new(pause: Duration) -> Self {
        Self {
            dials: Vec::new(),
            paused: Vec::new(),
            pause,
        }
    }

    pub(crate) fn is_dialing(&self, computer: &ComputerId) -> bool {
        self.dials.iter().any(|dial| &dial.computer == computer)
    }

    /// Until when a computer is left alone. None when it is not.
    pub(crate) fn rests_until(&self, computer: &ComputerId) -> Option<Timestamp> {
        let mut paused = self.paused.iter();
        paused
            .find(|one| &one.computer == computer)
            .map(|one| one.again)
    }

    /// Starts dialing `computer` at the first of `addresses`. Returns the address to dial, or `None` when it has none
    /// or is being dialed already. Then those of `addresses` it was not dialed at yet are what is still to try: mDNS
    /// may tell the one that works after the others (#144).
    pub(crate) fn start(
        &mut self,
        computer: ComputerId,
        addresses: Vec<SocketAddr>,
    ) -> Option<SocketAddr> {
        self.paused.retain(|one| one.computer != computer);
        if let Some(dial) = self.dials.iter_mut().find(|dial| dial.computer == computer) {
            dial.rest = addresses
                .into_iter()
                .filter(|address| *address != dial.at && !dial.missed.contains(address))
                .collect();
            return None;
        }
        let mut rest = VecDeque::from(addresses);
        let at = rest.pop_front()?;
        self.dials.push(Dial {
            computer,
            at,
            missed: Vec::new(),
            rest,
        });
        Some(at)
    }

    /// The computer being dialed at `address`.
    pub(crate) fn computer_at(&self, address: SocketAddr) -> Option<&ComputerId> {
        self.dials
            .iter()
            .find(|dial| dial.at == address)
            .map(|dial| &dial.computer)
    }

    /// A dial to `address` stood: that computer is no longer being dialed.
    pub(crate) fn reached(&mut self, address: SocketAddr) {
        self.dials.retain(|dial| dial.at != address);
    }

    /// A dial to `address` reached no Burrow. Returns the next address of that computer to dial; when none is left,
    /// it is no longer being dialed, and may be again after the pause.
    pub(crate) fn missed(&mut self, address: SocketAddr, now: Timestamp) -> Option<SocketAddr> {
        let index = self.dials.iter().position(|dial| dial.at == address)?;
        let dial = &mut self.dials[index];
        if let Some(next) = dial.rest.pop_front() {
            dial.missed.push(address);
            dial.at = next;
            return Some(next);
        }
        let computer = self.dials.remove(index).computer;
        self.pause(computer, now);
        None
    }

    /// Leaves `computer` alone for the pause.
    pub(crate) fn pause(&mut self, computer: ComputerId, now: Timestamp) {
        self.paused.retain(|one| one.computer != computer);
        self.paused.push(Paused {
            computer,
            again: now + self.pause,
        });
    }

    /// Takes the computers on `desk` whose pause is over. One that is not on the desk keeps waiting until the user
    /// places it.
    pub(crate) fn take_due(&mut self, now: Timestamp, desk: &Desk) -> Vec<ComputerId> {
        self.paused
            .extract_if(.., |one| one.again <= now && desk.holds(&one.computer))
            .map(|one| one.computer)
            .collect()
    }

    /// When the first of the computers on `desk` may be dialed again.
    pub(crate) fn wake_at(&self, desk: &Desk) -> Option<Timestamp> {
        self.paused
            .iter()
            .filter(|one| desk.holds(&one.computer))
            .map(|one| one.again)
            .min()
    }

    /// The computer left: what is still on its way is not followed up.
    pub(crate) fn forget(&mut self, computer: &ComputerId) {
        self.dials.retain(|dial| &dial.computer != computer);
        self.paused.retain(|one| &one.computer != computer);
    }
}
