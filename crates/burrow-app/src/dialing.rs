use std::collections::VecDeque;
use std::net::SocketAddr;

use burrow_domain::ComputerId;

/// The computers being dialed, each at one address at a time.
///
/// Two connections dialed from the same side keep "the first to stand", but two dialed at once may stand in a different
/// order on the two computers. Each would then keep another one and close the one the other kept, and both would be
/// lost. With one address at a time, two connections dialed from the same side never stand together.
pub(crate) struct Dialing {
    dials: Vec<Dial>,
}

struct Dial {
    computer: ComputerId,
    /// Dialed now.
    at: SocketAddr,
    /// Still to try, in order.
    rest: VecDeque<SocketAddr>,
}

impl Dialing {
    pub(crate) fn new() -> Self {
        Self { dials: Vec::new() }
    }

    /// Starts dialing `computer` at the first of `addresses`. Returns the address to dial, or `None` when it is
    /// being dialed already or has no address.
    pub(crate) fn start(
        &mut self,
        computer: ComputerId,
        addresses: Vec<SocketAddr>,
    ) -> Option<SocketAddr> {
        if self.dials.iter().any(|dial| dial.computer == computer) {
            return None;
        }
        let mut rest = VecDeque::from(addresses);
        let at = rest.pop_front()?;
        self.dials.push(Dial { computer, at, rest });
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
    /// it is no longer being dialed.
    pub(crate) fn missed(&mut self, address: SocketAddr) -> Option<SocketAddr> {
        let index = self.dials.iter().position(|dial| dial.at == address)?;
        let dial = &mut self.dials[index];
        if let Some(next) = dial.rest.pop_front() {
            dial.at = next;
            return Some(next);
        }
        self.dials.remove(index);
        None
    }

    /// The computer left: what is still on its way is not followed up.
    pub(crate) fn forget(&mut self, computer: &ComputerId) {
        self.dials.retain(|dial| &dial.computer != computer);
    }
}
