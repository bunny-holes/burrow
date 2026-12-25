use serde::{Deserialize, Serialize};

use crate::computer::{Computer, ComputerId};
use crate::desk::{Arranger, Cell, Desk, Followed, Placed};
use crate::input::Edge;
use crate::mark::Mark;
use crate::network::NetworkId;
use crate::place::{Place, PlaceId, PlaceName};
use crate::tailscale::TailscaleWay;

/// Where this computer is, as far as the network it is on says.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Whereabouts {
    /// Between two networks, or at the start: which one it is on is not known yet. `last` is the place it was at, whose
    /// desk stays in sight.
    Between { last: Option<PlaceId> },
    /// On a network that belongs to no place. None: on no network, or on one that cannot be told from another.
    Outside { network: Option<NetworkId> },
    /// At a place, on one of its networks. Only here is anything shared.
    At { place: PlaceId, network: NetworkId },
}

impl Whereabouts {
    /// The place whose desk is in sight.
    pub fn place(self) -> Option<PlaceId> {
        match self {
            Self::Between { last } => last,
            Self::Outside { .. } => None,
            Self::At { place, .. } => Some(place),
        }
    }

    /// The network this computer is on, while it is known.
    pub fn network(self) -> Option<NetworkId> {
        match self {
            Self::Between { .. } => None,
            Self::Outside { network } => network,
            Self::At { network, .. } => Some(network),
        }
    }
}

/// What is kept of the places between starts. It comes back from a file, so nothing in it is taken to fit.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct KeptPlaces {
    pub places: Vec<KeptPlace>,
    /// The computers trusted that stand on no desk.
    pub unplaced: Vec<Computer>,
    /// The one desk an earlier build kept, which knew no places. Empty in what this build keeps, unless no network has
    /// come up since it was read.
    pub desk_without_a_place: Vec<Placed>,
    /// Where the computers trusted answer over Tailscale, as each told last.
    pub ways: Vec<KeptWay>,
}

/// Where one computer answers over Tailscale.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KeptWay {
    pub computer: ComputerId,
    pub way: TailscaleWay,
}

/// One place as it is kept. This computer is not among `computers`: it stands in the middle of every desk.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KeptPlace {
    pub name: PlaceName,
    pub mark: Mark,
    pub networks: Vec<NetworkId>,
    pub computers: Vec<Placed>,
}

/// The places a person named, each with a desk of its own, and which of them this computer is at. A network belongs to
/// one place at most, and no two places have one name or one mark.
///
/// A computer that stands on any of these desks is trusted, and so is one left without a desk when its place was
/// forgotten (`unplaced`): trust is the pairing's, not the desk's. The one exception is a computer just put on the desk
/// in sight whose code has not been typed yet. Only the caller knows those, so whoever keeps or forgets a desk here has
/// to say who on it is trusted.
#[derive(Clone, Debug)]
pub struct Places {
    this_computer: Computer,
    /// In the order they were made.
    all: Vec<Place>,
    whereabouts: Whereabouts,
    /// The desk in sight outside of every place: this computer alone. Nothing else is ever put on it.
    alone: Desk,
    /// Computers left without a desk when their places were forgotten, in that order. One put on a desk since stays here
    /// too, so taking back that placing does not end a pairing it did not begin.
    unplaced: Vec<Computer>,
    /// Where they answer over Tailscale, one for each at most. Only of computers known here.
    ways: Vec<KeptWay>,
    /// The place made of the one desk an earlier build kept. It takes the first network this computer is on.
    takes_first_network: Option<PlaceId>,
    next_id: u32,
}

impl Places {
    /// No places yet, and the network not known.
    pub fn new(this_computer: Computer) -> Self {
        Self {
            alone: Desk::new(this_computer.clone()),
            this_computer,
            all: Vec::new(),
            whereabouts: Whereabouts::Between { last: None },
            unplaced: Vec::new(),
            ways: Vec::new(),
            takes_first_network: None,
            next_id: 1,
        }
    }

    /// The places as they were kept, with the network not known yet. What does not fit is left out rather than believed:
    /// a place with the name of one before it, a network of one before it, and a computer without a desk that has one or
    /// is there twice. A mark taken already is changed for a free one.
    ///
    /// The one desk of an earlier build becomes a place of its own when any computer stands on it. It waits for the
    /// first network, so whoever shared a desk before goes on without doing anything.
    pub fn restore(this_computer: Computer, kept: KeptPlaces) -> Self {
        let mut places = Self::new(this_computer);
        for kept in kept.places {
            if places.named(&kept.name).is_none() {
                places.restore_place(kept);
            }
        }
        if places.all.is_empty() {
            let desk = Desk::restore(places.this_computer.clone(), kept.desk_without_a_place);
            if desk.others().next().is_some() {
                let id = places.add(PlaceName::of_the_first_desk(), Mark::next(&[]), desk);
                places.takes_first_network = Some(id);
            }
        }
        for computer in kept.unplaced {
            if computer.id != places.this_computer.id && !places.knows(&computer.id) {
                places.unplaced.push(computer);
            }
        }
        for kept in kept.ways {
            places.learn_way(&kept.computer, kept.way);
        }
        places
    }

    fn restore_place(&mut self, kept: KeptPlace) {
        let mark = if self.has_mark(kept.mark) {
            self.suggested_mark()
        } else {
            kept.mark
        };
        let mut networks: Vec<NetworkId> = Vec::new();
        for network in kept.networks {
            if self.place_of(network).is_none() && !networks.contains(&network) {
                networks.push(network);
            }
        }
        let desk = Desk::restore(self.this_computer.clone(), kept.computers);
        let id = self.add(kept.name, mark, desk);
        if let Some(place) = self.find_mut(id) {
            place.networks = networks;
        }
    }

    /// What to keep for the next start. `trusted` says whether a computer on the desk in sight is: one whose code has not
    /// been typed yet is left out, as the next start trusts what it finds here.
    pub fn keep(&self, trusted: impl Fn(&ComputerId) -> bool) -> KeptPlaces {
        let computers = |place: &Place| -> Vec<Placed> {
            place
                .desk
                .others()
                .filter(|placed| trusted(&placed.computer.id))
                .cloned()
                .collect()
        };
        let waiting = self.takes_first_network.and_then(|id| self.find(id));
        KeptPlaces {
            places: self
                .all
                .iter()
                .filter(|place| Some(place.id) != self.takes_first_network)
                .map(|place| KeptPlace {
                    name: place.name.clone(),
                    mark: place.mark,
                    networks: place.networks.clone(),
                    computers: computers(place),
                })
                .collect(),
            unplaced: self
                .unplaced
                .iter()
                .filter(|computer| self.places_of(&computer.id).next().is_none())
                .cloned()
                .collect(),
            desk_without_a_place: waiting.map_or_default(computers),
            ways: self
                .ways
                .iter()
                .filter(|kept| trusted(&kept.computer))
                .cloned()
                .collect(),
        }
    }

    /// In the order they were made.
    pub fn iter(&self) -> impl Iterator<Item = &Place> {
        self.all.iter()
    }

    /// The place with this id. None once it was forgotten.
    pub fn find(&self, id: PlaceId) -> Option<&Place> {
        self.all.iter().find(|place| place.id == id)
    }

    fn find_mut(&mut self, id: PlaceId) -> Option<&mut Place> {
        self.all.iter_mut().find(|place| place.id == id)
    }

    /// The place a person reads this name as.
    pub fn named(&self, name: &PlaceName) -> Option<&Place> {
        self.all.iter().find(|place| place.name.reads_as(name))
    }

    fn has_mark(&self, mark: Mark) -> bool {
        self.all.iter().any(|place| place.mark == mark)
    }

    /// The mark to offer for a new place.
    pub fn suggested_mark(&self) -> Mark {
        let used: Vec<Mark> = self.all.iter().map(|place| place.mark).collect();
        Mark::next(&used)
    }

    fn place_of(&self, network: NetworkId) -> Option<PlaceId> {
        self.all
            .iter()
            .find(|place| place.networks.contains(&network))
            .map(|place| place.id)
    }

    pub fn whereabouts(&self) -> Whereabouts {
        self.whereabouts
    }

    /// The place whose desk is in sight: the one this computer is at, or was at until its network changed.
    pub fn here(&self) -> Option<&Place> {
        self.find(self.whereabouts.place()?)
    }

    /// The desk in sight. Outside of every place this computer stands on it alone.
    pub fn desk(&self) -> &Desk {
        self.here().map_or(&self.alone, |place| &place.desk)
    }

    /// The desk in sight, to put others on. None outside.
    fn desk_mut(&mut self) -> Option<&mut Desk> {
        let here = self.whereabouts.place()?;
        self.find_mut(here).map(|place| &mut place.desk)
    }

    // --- The network -------------------------------------------------------------------------------------------------

    /// The network went away or changed, and which one it is now is not known yet.
    pub fn leave(&mut self) {
        self.whereabouts = Whereabouts::Between {
            last: self.whereabouts.place(),
        };
    }

    /// This computer is on `network` now: the place it belongs to opens, or none does. None for a network that cannot be
    /// told from another. Whether a place took the network, which is to be kept: the one made of an earlier build's desk
    /// takes the first.
    pub fn arrive(&mut self, network: Option<NetworkId>) -> bool {
        self.whereabouts = Whereabouts::Outside { network };
        let Some(network) = network else {
            return false;
        };
        let mut taken = false;
        if let Some(first) = self.takes_first_network.take()
            && self.place_of(network).is_none()
            && let Some(place) = self.find_mut(first)
        {
            place.networks.push(network);
            taken = true;
        }
        if let Some(place) = self.place_of(network) {
            self.whereabouts = Whereabouts::At { place, network };
        }
        taken
    }

    fn is_outside_on(&self, network: NetworkId) -> bool {
        let here = Whereabouts::Outside {
            network: Some(network),
        };
        self.whereabouts == here
    }

    /// The person says `network` is a new place. Its desk holds only this computer. Whether it was made: only outside on
    /// that very network, since the person may have answered for one this computer has left, and with a name and a mark
    /// no other place has.
    pub fn make(&mut self, network: NetworkId, name: PlaceName, mark: Mark) -> bool {
        if !self.is_outside_on(network) || self.named(&name).is_some() || self.has_mark(mark) {
            return false;
        }
        let desk = Desk::new(self.this_computer.clone());
        let place = self.add(name, mark, desk);
        self.join(network, place)
    }

    fn add(&mut self, name: PlaceName, mark: Mark, desk: Desk) -> PlaceId {
        let id = PlaceId::new(self.next_id);
        self.next_id += 1;
        self.all.push(Place {
            id,
            name,
            mark,
            networks: Vec::new(),
            desk,
        });
        id
    }

    /// The person says `network` is one more of a place they have, whose desk opens now. Whether it was added: only
    /// outside on that very network.
    pub fn join(&mut self, network: NetworkId, place: PlaceId) -> bool {
        if !self.is_outside_on(network) {
            return false;
        }
        let Some(place) = self.find_mut(place) else {
            return false;
        };
        place.networks.push(network);
        self.whereabouts = Whereabouts::At {
            place: place.id,
            network,
        };
        true
    }

    /// The person says `network` is not this place: it belongs to none from now on, and this computer is outside. The
    /// place keeps its desk and its other networks. Whether it was forgotten: only while at a place on that very network.
    pub fn forget_network(&mut self, network: NetworkId) -> bool {
        let Whereabouts::At { place, network: on } = self.whereabouts else {
            return false;
        };
        if on != network {
            return false;
        }
        if let Some(place) = self.find_mut(place) {
            place.networks.retain(|known| *known != network);
        }
        self.whereabouts = Whereabouts::Outside {
            network: Some(network),
        };
        true
    }

    /// Gives a place another name, another mark or both. Whether it did: not when another place has either.
    pub fn rename(&mut self, id: PlaceId, name: PlaceName, mark: Mark) -> bool {
        let clashes = self
            .all
            .iter()
            .any(|place| place.id != id && (place.name.reads_as(&name) || place.mark == mark));
        let Some(place) = self.find_mut(id).filter(|_| !clashes) else {
            return false;
        };
        place.name = name;
        place.mark = mark;
        true
    }

    /// Forgets a place, its desk and its networks. The pairings stay: the computers that stand on no other desk are kept
    /// without one. `trusted` says whether a computer on the desk in sight is, as in `keep`. Whether it was forgotten:
    /// not while the network is not known, when it may be this place's.
    pub fn forget(&mut self, id: PlaceId, trusted: impl Fn(&ComputerId) -> bool) -> bool {
        if matches!(self.whereabouts, Whereabouts::Between { .. }) {
            return false;
        }
        let Some(at) = self.all.iter().position(|place| place.id == id) else {
            return false;
        };
        let forgotten = self.all.remove(at);
        for placed in forgotten.desk.others() {
            let computer = &placed.computer;
            if trusted(&computer.id) && !self.knows(&computer.id) {
                self.unplaced.push(computer.clone());
            }
        }
        self.forget_ways();
        if self.takes_first_network == Some(id) {
            self.takes_first_network = None;
        }
        if let Whereabouts::At { place, network } = self.whereabouts
            && place == id
        {
            self.whereabouts = Whereabouts::Outside {
                network: Some(network),
            };
        }
        true
    }

    // --- The computers ------------------------------------------------------------------------------------------------

    /// Whether the computer stands on any desk here, or is kept without one.
    pub fn knows(&self, id: &ComputerId) -> bool {
        self.places_of(id).next().is_some() || self.unplaced.iter().any(|known| &known.id == id)
    }

    /// The places on whose desks the computer stands.
    pub fn places_of(&self, id: &ComputerId) -> impl Iterator<Item = &Place> {
        self.all
            .iter()
            .filter(move |place| place.desk.others().any(|placed| &placed.computer.id == id))
    }

    /// The computers that are not on the desk in sight, each once, with the first place it is on: in the order of the
    /// places, and last those without a desk.
    pub fn elsewhere(&self) -> Vec<(&Computer, Option<PlaceId>)> {
        let mut elsewhere: Vec<(&Computer, Option<PlaceId>)> = Vec::new();
        let in_places = self.all.iter().flat_map(|place| {
            let others = place.desk.others();
            others.map(|placed| (&placed.computer, Some(place.id)))
        });
        let unplaced = self.unplaced.iter().map(|computer| (computer, None));
        for (computer, place) in in_places.chain(unplaced) {
            let listed = elsewhere.iter().any(|(other, _)| other.id == computer.id);
            if !listed && !self.desk().holds(&computer.id) {
                elsewhere.push((computer, place));
            }
        }
        elsewhere
    }

    /// Where the computers known here answer over Tailscale, as far as they told.
    pub fn ways(&self) -> impl Iterator<Item = &KeptWay> {
        self.ways.iter()
    }

    /// Where a computer answers over Tailscale. None when it never told, or is not known.
    pub fn way_to(&self, id: &ComputerId) -> Option<TailscaleWay> {
        let kept = self.ways.iter().find(|kept| &kept.computer == id)?;
        Some(kept.way)
    }

    /// Notes where a computer answers over Tailscale, in place of what it told before, and of another that answered there:
    /// two accounts of one computer share its addresses. Whether that is news: never of one that is not known.
    pub fn learn_way(&mut self, id: &ComputerId, way: TailscaleWay) -> bool {
        if !self.knows(id) || self.way_to(id) == Some(way) {
            return false;
        }
        self.ways
            .retain(|kept| &kept.computer != id && kept.way != way);
        self.ways.push(KeptWay {
            computer: id.clone(),
            way,
        });
        true
    }

    /// Forgets the ways to computers that are not known any more.
    fn forget_ways(&mut self) {
        let mut ways = std::mem::take(&mut self.ways);
        ways.retain(|kept| self.knows(&kept.computer));
        self.ways = ways;
    }

    /// Puts a computer in a free cell of the desk in sight, as `Desk::place` does. Whether it was placed: never outside.
    pub fn place(&mut self, computer: Computer, cell: Cell) -> bool {
        self.desk_mut()
            .is_some_and(|desk| desk.place(computer, cell))
    }

    /// Puts a computer beside this one on the desk in sight, as `Desk::place_beside` does. None outside.
    pub fn place_beside(&mut self, computer: Computer) -> Option<Cell> {
        self.desk_mut()?.place_beside(computer)
    }

    /// Shows a computer that arranges the two where it asks on the desk in sight, as `Desk::follow` does. None outside.
    pub fn follow(&mut self, computer: Computer, cell: Cell) -> Option<Followed> {
        self.desk_mut()?.follow(computer, cell)
    }

    /// Moves a computer on the desk in sight, as `Desk::move_to` does.
    pub fn move_to(&mut self, id: &ComputerId, cell: Cell) -> bool {
        self.desk_mut().is_some_and(|desk| desk.move_to(id, cell))
    }

    /// Moves a computer on the desk in sight by one cell, as `Desk::nudge` does.
    pub fn nudge(&mut self, id: &ComputerId, toward: Edge) -> bool {
        self.desk_mut().is_some_and(|desk| desk.nudge(id, toward))
    }

    /// Says who arranges a computer on the desk in sight, as `Desk::set_arranger` does.
    pub fn set_arranger(&mut self, id: &ComputerId, arranger: Arranger) -> bool {
        self.desk_mut()
            .is_some_and(|desk| desk.set_arranger(id, arranger))
    }

    /// Takes a computer off the desk in sight and no other. It is not known any more unless it was before it came on this
    /// one: from another desk, or without one. Whether it was there.
    pub fn take_off(&mut self, id: &ComputerId) -> bool {
        let was_there = self.desk_mut().is_some_and(|desk| desk.remove(id));
        self.forget_ways();
        was_there
    }

    /// Ends what this computer knows of another: it comes off every desk and is trusted no more. The pairing is one for
    /// all places. Whether it was known.
    pub fn forget_computer(&mut self, id: &ComputerId) -> bool {
        let known = self.knows(id);
        for place in &mut self.all {
            place.desk.remove(id);
        }
        self.unplaced.retain(|computer| &computer.id != id);
        self.forget_ways();
        known
    }
}

#[cfg(test)]
mod tests;
