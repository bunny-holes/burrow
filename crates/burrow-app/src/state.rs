use std::time::Duration;

use burrow_domain::{
    Arranger, Cell, Computer, ComputerKey, Edge, Fingerprint, Join, Place, Placed, Places,
    ReturnHome, Shelf, Timestamp, WindowFocus,
};

use crate::airdrop::{self, AirDropWatch};
use crate::connections::{self, Connections};
use crate::control::{self, Flood};
use crate::dialing::{Dialing, PAUSE_NEARBY};
use crate::held::Held;
use crate::keys::{self, Introducing};
use crate::news::News;
use crate::pairing::{self, Ask, Unsettled, Waiting};
use crate::port::input_capture::Screen;
use crate::port::remote::Host;
use crate::port::transport::ConnectionId;
use crate::remote_desktop::RemoteDesktopWatch;
use crate::snapshot::{
    ComputerStatus, DeskJoin, DiscoveryStatus, Far, InputStatus, LastClipboard, ListeningStatus,
    NamedPlace, OnDesk, PairingAsk, Reach, SecureDesktop, Sharing, Snapshot, Toast, TrustAsk,
    WindowNotice, WindowToast,
};
use crate::tailscale::{self, OverTailscale};

/// Everything the core knows. Only `update` changes it.
pub struct State {
    pub(crate) this_computer: Computer,
    pub(crate) this_fingerprint: Fingerprint,
    pub(crate) phase: Phase,
    pub(crate) updates: crate::updates::Updates,
    /// The places and which one this computer is at. The desk in sight is the one there.
    pub(crate) places: Places,
    pub(crate) shelf: Shelf,
    pub(crate) window: WindowFocus,
    pub(crate) notice: Option<WindowNotice>,
    /// News that is held for a moment before it is told.
    pub(crate) news: News,
    pub(crate) toast: Option<WindowToast>,
    /// Computers that placed this one and ask the user to place them too, the oldest first.
    pub(crate) asks: Vec<Ask>,
    /// Computers the user placed on the desk in sight whose code has not been typed there yet.
    pub(crate) waiting: Vec<Waiting>,
    /// Paired computers whose desks and this one's disagree on where the two stand.
    pub(crate) unsettled: Vec<Unsettled>,
    /// The key the user pasted, while the window asks whether to trust it.
    pub(crate) pasted: Option<ComputerKey>,
    /// The hosts of the user's SSH config, as read at the start.
    pub(crate) ssh_hosts: Vec<Host>,
    /// The pairing over SSH that runs, if one does: one at a time.
    pub(crate) introducing: Option<Introducing>,
    pub(crate) last_clipboard: Option<LastClipboard>,
    pub(crate) notices_shown: u64,
    pub(crate) toasts_shown: u64,
    pub(crate) discovery: DiscoveryStatus,
    pub(crate) listening: ListeningStatus,
    /// The connections to computers nearby. What the two say on them is about the desk in sight.
    pub(crate) connections: Connections,
    pub(crate) dialing: Dialing,
    /// The connections to paired computers that are somewhere else.
    pub(crate) tailscale: OverTailscale,
    pub(crate) control: Control,
    pub(crate) return_home: ReturnHome,
    /// How many inputs were sent or handed to emulation since `control` last changed.
    pub(crate) inputs: u64,
    /// Which edges are watched now, in the order of `Edge::ALL`.
    pub(crate) watched: [bool; Edge::ALL.len()],
    /// Keys and buttons held down here, and a gesture open here, since `control` last changed. While sending it holds
    /// only the gesture sent, so the rest of one begun before a crossing is not sent without its beginning.
    pub(crate) held: Held,
    /// When input or a probe last came from the computer in control.
    pub(crate) last_input: Timestamp,
    /// The inputs put in during the current second, to tell a person from a flood.
    pub(crate) flood: Flood,
    /// The edge the pointer last came onto this computer over. While receiving it is watched, so the computer in
    /// control hears the pointer reach it even when the way back runs through a computer not beside this one.
    pub(crate) arrived: Option<Edge>,
    /// Whether this computer's own mouse and keyboard are watched now.
    pub(crate) watching_own_input: bool,
    /// Whether the OS lets Burrow use the mouse and keyboard.
    pub(crate) input: InputStatus,
    pub(crate) screen: Screen,
    /// Whether other computers can use the lock screen here; none where nobody chose.
    secure_desktop: Option<SecureDesktop>,
    /// When to start the mouse and keyboard again, while the OS has not allowed them yet.
    pub(crate) input_retry_at: Option<Timestamp>,
    /// `AirDrop`, and which connections go over Wi-Fi, for the notice that `AirDrop` slows them.
    pub(crate) airdrop: AirDropWatch,
    /// Remote Desktop to this computer, for the paired ones to hear of and turn on.
    pub(crate) remote_desktop: RemoteDesktopWatch,
}

/// Who holds the mouse and keyboard the user is touching, and where the pointer is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Control {
    /// The pointer is on this computer and this computer is in control of itself.
    Here,
    /// This computer is in control and the pointer is on `to`. This computer's capture holds the mouse and keyboard.
    Sending { to: Fingerprint },
    /// `from` is in control and the pointer is on this computer. Its input is put in.
    Receiving { from: Fingerprint },
}

impl Control {
    /// The other computer this control is with, if any.
    pub(crate) fn peer(self) -> Option<Fingerprint> {
        match self {
            Self::Here => None,
            Self::Sending { to: other } | Self::Receiving { from: other } => Some(other),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Phase {
    NotStarted(Sharing),
    /// The user has sharing on. `since` is the last start, at launch or by the user, or when this computer came to the
    /// place it is at, if that was later.
    Sharing {
        since: Timestamp,
    },
    /// The user stopped sharing. The app runs on: the desk can still be changed.
    Stopped,
    Over(Ending),
}

/// How the core ended, and so what becomes of the app.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ending {
    Quit,
    /// It ends to be started again at once.
    StartAgain,
    /// The replacement is in place. Preserve the sharing choice through the restart.
    Updated(Sharing),
}

impl State {
    pub fn new(this_computer: Computer, this_fingerprint: Fingerprint) -> Self {
        Self::starting(this_computer, this_fingerprint, Sharing::On)
    }

    pub fn starting(
        this_computer: Computer,
        this_fingerprint: Fingerprint,
        sharing: Sharing,
    ) -> Self {
        Self {
            places: Places::new(this_computer.clone()),
            shelf: Shelf::new(this_computer.id.clone()),
            this_computer,
            this_fingerprint,
            phase: Phase::NotStarted(sharing),
            updates: crate::updates::Updates::default(),
            window: WindowFocus::default(),
            notice: None,
            news: News::default(),
            toast: None,
            asks: Vec::new(),
            waiting: Vec::new(),
            unsettled: Vec::new(),
            pasted: None,
            ssh_hosts: Vec::new(),
            introducing: None,
            last_clipboard: None,
            notices_shown: 0,
            toasts_shown: 0,
            discovery: DiscoveryStatus::Off,
            listening: ListeningStatus::Off,
            connections: Connections::new(),
            dialing: Dialing::new(PAUSE_NEARBY),
            tailscale: OverTailscale::new(),
            control: Control::Here,
            return_home: ReturnHome::default(),
            inputs: 0,
            watched: [false; Edge::ALL.len()],
            held: Held::default(),
            last_input: Timestamp::default(),
            flood: Flood::default(),
            arrived: None,
            watching_own_input: false,
            input: InputStatus::Checking,
            screen: Screen::Ready,
            secure_desktop: None,
            input_retry_at: None,
            airdrop: AirDropWatch::new(),
            remote_desktop: RemoteDesktopWatch::new(),
        }
    }

    /// This computer has `AirDrop`: while sharing has a connection standing, the core checks whether `AirDrop` slows
    /// it.
    pub fn watch_airdrop(&mut self) {
        self.airdrop.exists();
    }

    /// This system can have Remote Desktop: the core reads whether it is on and says so to every paired computer, and
    /// turns it on when one asks.
    pub fn watch_remote_desktop(&mut self) {
        self.remote_desktop.exists();
    }

    /// A paired computer can wake and drive this session even while it is locked.
    /// Never advertise access to another user's console.
    pub(crate) fn input_access(&self) -> InputStatus {
        if self.input.controllable() && self.screen == Screen::Unknown {
            InputStatus::Unavailable
        } else {
            self.input
        }
    }

    /// Whether other computers can use the lock screen here, as whoever installed Burrow chose. The adapter that puts
    /// their input in keeps to it; the window says it.
    pub fn secure_desktop_is(&mut self, choice: SecureDesktop) {
        self.secure_desktop = Some(choice);
    }

    /// When the core wants to be woken if nothing else comes first (`Msg::Woke`); `None` when it waits for news only.
    pub fn wake_at(&self) -> Option<Timestamp> {
        [
            control::wake_at(self),
            self.input_retry_at,
            self.airdrop.wake_at(),
            self.updates.wake_at(),
            self.remote_desktop.wake_at(),
            self.dialing.wake_at(self.places.desk()),
            tailscale::wake_at(self),
            self.news.wake_at(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    pub fn snapshot(&self) -> Snapshot {
        let desk: Vec<OnDesk> = self
            .places
            .desk()
            .placed()
            .iter()
            .map(|placed| self.on_desk(placed))
            .collect();
        Snapshot {
            this_computer: self.this_computer.clone(),
            this_fingerprint: self.this_fingerprint,
            sharing: self.sharing(),
            automatic_updates: self.updates.setting,
            whereabouts: self.places.whereabouts(),
            places: self
                .places
                .iter()
                .map(|place| self.named_place(place))
                .collect(),
            suggested_mark: self.places.suggested_mark(),
            tailscale: self.tailscale.here,
            elsewhere: self.elsewhere(),
            joins: self.desk_joins(&desk),
            desk,
            shelf: self.shelf.computers(self.places.desk()),
            notice: self.notice.clone(),
            toast: self.toast.clone(),
            pairing: self.asks.first().map(|ask| PairingAsk {
                computer: ask.computer.clone(),
                wrong: ask.wrong,
                namesake: pairing::namesake(self, &ask.computer)
                    .map(|placed| placed.computer.clone()),
            }),
            trusting: self.pasted.as_ref().map(|key| TrustAsk {
                key: key.clone(),
                namesake: pairing::namesake(self, &key.computer())
                    .map(|placed| placed.computer.clone()),
            }),
            pairing_over_ssh: self
                .introducing
                .as_ref()
                .map(|introducing| introducing.host.clone()),
            last_clipboard: self.last_clipboard.clone(),
            discovery: self.discovery.clone(),
            listening: self.listening.clone(),
            connections: self
                .connections
                .snapshot()
                .chain(self.tailscale.connections.snapshot())
                .collect(),
            key_exchange: connections::weakest_key_exchange(
                self.connections
                    .iter()
                    .chain(self.tailscale.connections.iter()),
            ),
            input: self.input,
            secure_desktop: self.secure_desktop,
            airdrop_notice: airdrop::notice(self),
            in_control: control::in_control(self),
        }
    }

    /// The paired computers that are not on the desk in sight, and those of it that are somewhere else now, as a laptop
    /// that was taken along. Its cell waits for it and shows it offline, so it is listed only while it is linked.
    fn elsewhere(&self) -> Vec<Far> {
        let far = self.places.elsewhere().into_iter();
        let far = far.map(|(computer, place)| Far {
            computer: computer.clone(),
            place,
            reach: if self.connections.is_connected_to(&computer.id) {
                Reach::Nearby
            } else {
                tailscale::reach(self, &computer.id)
            },
        });
        let here = self.places.here().map(Place::id);
        let taken_along = self.places.desk().others().filter_map(|placed| {
            let id = &placed.computer.id;
            let reach = tailscale::reach(self, id);
            let is_linked = matches!(reach, Reach::Tailscale { .. });
            (is_linked && !self.connections.is_connected_to(id)).then(|| Far {
                computer: placed.computer.clone(),
                place: here,
                reach,
            })
        });
        far.chain(taken_along).collect()
    }

    fn named_place(&self, place: &Place) -> NamedPlace {
        NamedPlace {
            id: place.id(),
            name: place.name().clone(),
            mark: place.mark(),
            networks: place.networks().len(),
            computers: place
                .desk()
                .others()
                .map(|placed| &placed.computer)
                .filter(|computer| !pairing::waits(self, &computer.id))
                .cloned()
                .collect(),
        }
    }

    pub(crate) fn sharing(&self) -> Sharing {
        match self.phase {
            Phase::Sharing { .. } => Sharing::On,
            Phase::NotStarted(_) | Phase::Stopped | Phase::Over(_) => Sharing::Stopped,
        }
    }

    fn desk_joins(&self, desk: &[OnDesk]) -> Vec<DeskJoin> {
        let reachable = |cell| {
            desk.iter()
                .find(|on_desk| on_desk.cell == cell)
                .is_some_and(|on_desk| match on_desk.status {
                    ComputerStatus::ThisComputer => self.input_access().controllable(),
                    ComputerStatus::Connected => self
                        .connections
                        .controllable(&on_desk.computer.id)
                        .is_some(),
                    _ => false,
                })
        };
        self.places
            .desk()
            .joins()
            .into_iter()
            .map(|join| {
                let live = reachable(join.from()) && reachable(join.to());
                DeskJoin {
                    join,
                    live,
                    round_trip: if live {
                        far_round_trip(join, desk)
                    } else {
                        None
                    },
                }
            })
            .collect()
    }

    fn on_desk(&self, placed: &Placed) -> OnDesk {
        let id = &placed.computer.id;
        let status = if *id == self.this_computer.id {
            ComputerStatus::ThisComputer
        } else {
            match (self.connections.standing_to(id), placed.arranger) {
                (Some(standing), _) if standing.paired => ComputerStatus::Connected,
                (Some(standing), Arranger::ThisComputer) => {
                    ComputerStatus::Waiting(standing.peer.code)
                }
                // It arranges the two and has not said so on this connection yet.
                (Some(_), Arranger::Other) | (None, _) => ComputerStatus::Offline,
            }
        };
        OnDesk {
            computer: placed.computer.clone(),
            cell: placed.cell,
            arranger: placed.arranger,
            status,
            round_trips: self.connections.round_trips_to(id),
            disagreement: pairing::disagreement(self, placed),
            ssh_host: (*id != self.this_computer.id)
                .then(|| keys::ssh_host_for(self, &placed.computer))
                .flatten(),
            namesake: pairing::namesake(self, &placed.computer)
                .map(|namesake| namesake.computer.clone()),
        }
    }

    /// The connections among which `connection` stands: those nearby, or those over Tailscale.
    pub(crate) fn connections_with(&mut self, connection: ConnectionId) -> &mut Connections {
        let over_tailscale = &mut self.tailscale.connections;
        if over_tailscale.fingerprint_on(connection).is_some() {
            over_tailscale
        } else {
            &mut self.connections
        }
    }

    pub(crate) fn show_toast(&mut self, toast: Toast) {
        self.toasts_shown += 1;
        self.toast = Some(WindowToast {
            number: self.toasts_shown,
            toast,
        });
    }

    /// The computer on the desk in sight with this proved fingerprint. Only one that is there is trusted with input or
    /// clipboard data: paired at another place alone, it shares nothing here.
    pub(crate) fn computer_on_desk(&self, fingerprint: Fingerprint) -> Option<&Computer> {
        self.places
            .desk()
            .placed()
            .iter()
            .map(|placed| &placed.computer)
            .find(|computer| computer.id.is_fingerprint(fingerprint))
    }

    /// How the core ended; none while it runs.
    pub fn ending(&self) -> Option<Ending> {
        match self.phase {
            Phase::Over(ending) => Some(ending),
            Phase::NotStarted(_) | Phase::Sharing { .. } | Phase::Stopped => None,
        }
    }
}

/// The last round trip to the end of `join` that is not this computer: the one it runs to when it runs from this
/// computer (the draft's `findLinks`), and the one it runs from otherwise.
fn far_round_trip(join: Join, desk: &[OnDesk]) -> Option<Duration> {
    let on_desk = |cell: Cell| desk.iter().find(|on_desk| on_desk.cell == cell);
    let from_this_computer =
        on_desk(join.from()).is_some_and(|from| from.status == ComputerStatus::ThisComputer);
    let far = if from_this_computer {
        join.to()
    } else {
        join.from()
    };
    on_desk(far)?.round_trips.last().copied()
}
