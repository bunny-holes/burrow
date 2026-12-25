//! The computers of `together`: each with a core of its own, and with its ports as their docs say they behave.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::airdrop::Visibility;
use burrow_app::port::input_capture::KEEP_FOR;
use burrow_app::port::transport::{Callers, ConnectionId, Event, Message, Transport};
use burrow_app::{ComputerStatus, Effect, InputStatus, Msg, State, update};
use burrow_domain::{
    Along, Arranger, Button, Cell, Computer, ComputerId, ComputerKey, Copied, Edge, Input,
    KeptPlaces, KeyCode, Nearby, Notice, NoticeKind, PlaceName, Placed, PortNumber, PortRange,
    Press, RemoteDesktopStatus, Tailscale, Timestamp, is_of_tailscale,
};
use burrow_testkit::build::{
    computer_with_fingerprint, fingerprint, kept_at_home, network, pairing_code, tailscale_on,
    tailscale_way,
};
use burrow_testkit::{FakeTransport, Wire};

use super::{Case, NAMES, NUMBERS, Step, status};

/// How long a connection hears nothing before it is over, and how long a dial waits for an answer, as in `burrow-net`.
const QUIET_LIMIT: u64 = 5_000;
const DIAL_PATIENCE: u64 = 2_000;
/// How long after Tailscale went on or off the system tells of it. The network can be faster.
const TOLD_AFTER: u64 = 300;

/// What a system is set to, which outlives a start of Burrow.
#[derive(Clone, Copy)]
pub(super) struct System {
    /// The network it is on.
    pub(super) on: u8,
    pub(super) refuses_input: bool,
    pub(super) airdrop: Visibility,
    /// None for a system that has none.
    pub(super) remote_desktop: Option<RemoteDesktopStatus>,
    pub(super) has_tailscale_on: bool,
}

/// One computer: its core, and its ports as they stand.
pub(super) struct One {
    pub(super) computer: Computer,
    number: u8,
    pub(super) system: System,
    kept: KeptPlaces,
    pub(super) state: State,
    pub(super) mailbox: VecDeque<Msg>,

    transport: FakeTransport,
    /// What the network brings, which is not in the mailbox yet.
    on_its_way: Arc<Mutex<VecDeque<Event>>>,
    /// Its connections as far as it heard of them, each with the number of the computer at the other end.
    connections: Vec<(ConnectionId, u8)>,
    /// Those of them that go over Tailscale.
    far: Vec<ConnectionId>,
    /// What it learns only after a while, and when: that a connection went quiet, or that a dial had no answer.
    later: Vec<(u64, Event)>,
    /// When it learns how its Tailscale is now.
    tailscale_told_at: Option<u64>,
    /// The port it listens on, while it does, and for whom. For everyone, it is told nearby and hears the others.
    listens: Option<(PortNumber, Callers)>,

    watched: Vec<Edge>,
    /// Until when the capture holds without being kept, while there is one.
    pub(super) captured_until: Option<u64>,
    /// What its person holds down in the capture.
    pub(super) hand: Vec<u8>,
    /// What another one holds down here.
    pub(super) down: Vec<Input>,
    watches_own_input: bool,
    put_in: bool,
    pub(super) is_blocked: bool,

    /// What was put on its clipboard last.
    pub(super) pasted: Option<Copied>,
    pub(super) ignores: Vec<usize>,
    /// How much it said, but for what goes on while it controls.
    pub(super) said: usize,
    /// News it told that was not so.
    pub(super) untrue: Option<Notice>,
}

pub(super) struct Together {
    pub(super) now: u64,
    wire: Wire,
    pub(super) all: Vec<One>,
    pub(super) in_vain: Option<usize>,
    detour: bool,
    /// Whose person did something since all kept up.
    did_something: Vec<usize>,
}

pub(super) fn at(millis: u64) -> Timestamp {
    Timestamp::from_start(Duration::from_millis(millis))
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).expect("a short time")
}

/// One of two keys, or for the last the left button.
pub(super) fn input(key: u8, press: Press) -> Input {
    if key == 2 {
        let button = Button::Left;
        return Input::Button { button, press };
    }
    let key = KeyCode::from_usage(0x04 + u16::from(key)).expect("a letter");
    Input::Key { key, press }
}

fn computer(index: usize) -> Computer {
    computer_with_fingerprint(NUMBERS[index], NAMES[index])
}

/// The places of the computer at `index` as an earlier start kept them: all in a row, paired, each arranged by the one
/// further left.
fn paired_places(index: usize, computers: usize) -> KeptPlaces {
    let others = (0..computers).filter(|other| *other != index);
    let placed = others.map(|other| Placed {
        computer: computer(other),
        cell: Cell::new(u8::try_from(2 + other - index).expect("small"), 1).expect("on the board"),
        arranger: if index < other {
            Arranger::ThisComputer
        } else {
            Arranger::Other
        },
    });
    kept_at_home(placed.collect())
}

fn is_of_the_transport(msg: &Msg) -> bool {
    matches!(
        msg,
        Msg::Connected { .. }
            | Msg::Unreachable { .. }
            | Msg::ConnectionClosed(_)
            | Msg::CodeChecked { .. }
            | Msg::ClipboardReceived { .. }
            | Msg::Received { .. }
            | Msg::WifiChecked { .. }
    )
}

fn is_of_the_discovery(msg: &Msg) -> bool {
    matches!(msg, Msg::NearbyHeard(_) | Msg::NearbyGone(_))
}

fn is_of_the_capture(msg: &Msg) -> bool {
    matches!(
        msg,
        Msg::Crossed { .. }
            | Msg::Reached { .. }
            | Msg::Captured(_)
            | Msg::CaptureReleased
            | Msg::OwnInput
    )
}

impl One {
    fn new(index: usize, wire: &Wire, kept: KeptPlaces, system: System) -> Self {
        let number = NUMBERS[index];
        let mut state = State::new(computer(index), fingerprint(number));
        state.watch_airdrop();
        if system.remote_desktop.is_some() {
            state.watch_remote_desktop();
        }
        Self {
            computer: computer(index),
            number,
            system,
            kept,
            state,
            mailbox: VecDeque::new(),
            transport: wire.join(fingerprint(number)).over_wifi(),
            on_its_way: Arc::default(),
            connections: Vec::new(),
            far: Vec::new(),
            later: Vec::new(),
            tailscale_told_at: None,
            listens: None,
            watched: Vec::new(),
            captured_until: None,
            hand: Vec::new(),
            down: Vec::new(),
            watches_own_input: false,
            put_in: false,
            is_blocked: false,
            pasted: None,
            ignores: Vec::new(),
            said: 0,
            untrue: None,
        }
    }

    /// Where it listens. It has two addresses.
    fn addresses(&self) -> Vec<SocketAddr> {
        let hosts = [[192, 0, 2, self.number], [198, 51, 100, self.number]];
        let on = |port: PortNumber| hosts.map(|host| SocketAddr::from((host, port.get())));
        self.port().map_or_else(Vec::new, |port| on(port).to_vec())
    }

    fn port(&self) -> Option<PortNumber> {
        self.listens.map(|(port, _)| port)
    }

    /// Whether it is told nearby.
    fn is_told(&self) -> bool {
        matches!(self.listens, Some((_, Callers::Everyone)))
    }

    /// Where it answers over Tailscale, from any network, while that is on.
    fn far_addresses(&self) -> Vec<SocketAddr> {
        let port = self.port().filter(|_| self.system.has_tailscale_on);
        port.map_or_else(Vec::new, |port| {
            tailscale_way(self.number, port).addresses_to_dial()
        })
    }

    /// How its Tailscale is, as the system tells it.
    fn tailscale(&self) -> Msg {
        Msg::TailscaleTold(if self.system.has_tailscale_on {
            tailscale_on(self.number)
        } else {
            Tailscale::Off
        })
    }

    /// What was told before the port stopped is not read any more, as in `run`.
    fn forget(&mut self, stale: fn(&Msg) -> bool) {
        self.mailbox.retain(|msg| !stale(msg));
    }

    /// Its transport stops, as it does before it starts again.
    fn stop_listening(&mut self) {
        self.transport.stop();
        self.listens = None;
        self.on_its_way.lock().expect("one thread").clear();
        self.connections.clear();
        self.far.clear();
        self.later.clear();
        self.forget(is_of_the_transport);
    }

    /// The capture ends: first the ups of what its person holds, then the word that it did.
    fn end_capture(&mut self) {
        if self.captured_until.take().is_none() {
            return;
        }
        for key in std::mem::take(&mut self.hand) {
            self.mailbox.push_back(Msg::Captured(input(key, Press::Up)));
        }
        self.mailbox.push_back(Msg::CaptureReleased);
    }

    fn press(&mut self, key: u8) {
        if self.captured_until.is_none() {
            return;
        }
        let held = self.hand.iter().position(|held| *held == key);
        let press = if let Some(at) = held {
            self.hand.remove(at);
            Press::Up
        } else {
            self.hand.push(key);
            Press::Down
        };
        self.mailbox.push_back(Msg::Captured(input(key, press)));
    }

    fn emulate(&mut self, input: Input) {
        self.put_in |= !self.is_blocked;
        let (down, press) = match input {
            Input::Key { key, press } => {
                let down = Press::Down;
                (Input::Key { key, press: down }, press)
            }
            Input::Button { button, press } => {
                let down = Press::Down;
                (
                    Input::Button {
                        button,
                        press: down,
                    },
                    press,
                )
            }
            _ => return,
        };
        self.down.retain(|held| *held != down);
        if press == Press::Down {
            self.down.push(down);
        }
    }

    /// The news is looked at as it is told: somebody reads it now.
    fn tell(&mut self, notice: Notice) {
        let snapshot = self.state.snapshot();
        let is_connected =
            status(&snapshot, &notice.computer.id) == Some(ComputerStatus::Connected);
        let is_so = match notice.kind {
            NoticeKind::Connected => is_connected,
            NoticeKind::Disconnected => !is_connected,
            _ => true,
        };
        if !is_so {
            self.untrue = Some(notice);
        }
    }

    pub(super) fn wants_to_wake(&self, now: u64) -> bool {
        self.state.wake_at().is_some_and(|wake| wake <= at(now))
    }

    fn is_busy(&self, now: u64) -> bool {
        !self.mailbox.is_empty()
            || !self.on_its_way.lock().expect("one thread").is_empty()
            || self.wants_to_wake(now)
    }

    /// When something happens to it by itself next.
    fn next(&self) -> Option<u64> {
        let wake = self.state.wake_at();
        let wake = wake.map(|wake| millis(wake.since(Timestamp::default())));
        let later = self.later.iter().map(|(until, _)| *until);
        wake.into_iter()
            .chain(self.captured_until)
            .chain(self.tailscale_told_at)
            .chain(later)
            .min()
    }
}

impl Together {
    pub(super) fn new(case: &Case) -> Self {
        let wire = Wire::new();
        let one = |index| {
            let kept = if case.paired {
                paired_places(index, case.computers)
            } else {
                kept_at_home(Vec::new())
            };
            let system = System {
                on: 1,
                refuses_input: false,
                airdrop: Visibility::Hidden,
                remote_desktop: (index > 0).then_some(RemoteDesktopStatus::Off),
                has_tailscale_on: case.tailscale,
            };
            One::new(index, &wire, kept, system)
        };
        let mut together = Self {
            now: 0,
            all: (0..case.computers).map(one).collect(),
            wire,
            in_vain: case.in_vain,
            detour: case.detour,
            did_something: Vec::new(),
        };
        for index in 0..case.computers {
            together.apply(index, Msg::Started);
        }
        together.settle(8_000);
        together
    }

    pub(super) fn others(&self, index: usize) -> impl Iterator<Item = usize> + use<> {
        (0..self.all.len()).filter(move |other| *other != index)
    }

    /// The core takes `msg`, and its ports do what it wants. What they answer at once it takes first.
    pub(super) fn apply(&mut self, index: usize, msg: Msg) {
        let mut replies = VecDeque::from([msg]);
        while let Some(msg) = replies.pop_front() {
            let mut effects = Vec::new();
            let _ = update(&mut self.all[index].state, at(self.now), msg, &mut effects);
            for effect in effects {
                self.perform(index, effect, &mut replies);
            }
        }
    }

    fn perform(&mut self, index: usize, effect: Effect, replies: &mut VecDeque<Msg>) {
        let now = self.now;
        let one = &mut self.all[index];
        match effect {
            Effect::RecallPlaces => replies.push_back(Msg::PlacesRecalled(Ok(one.kept.clone()))),
            Effect::KeepPlaces(kept) => one.kept = kept,
            Effect::WatchNetwork => {
                let tailscale = one.tailscale();
                one.mailbox.push_back(tailscale);
                self.settle_network(index);
            }
            Effect::Listen { ports, callers } => {
                one.stop_listening();
                // The wire tells computers by the port alone, so each has another one, and has it at every start.
                let own = ports.numbers().nth(index).expect("one for each");
                let ports = PortRange::new(own, own).expect("one port");
                let queue = Arc::clone(&one.on_its_way);
                let sink = Sink::new(move |event| {
                    queue.lock().expect("one thread").push_back(event);
                });
                let port = one
                    .transport
                    .start(ports, callers, sink)
                    .expect("a port is free");
                one.listens = Some((port, callers));
                replies.push_back(Msg::Listening(port));
            }
            Effect::StopListening => one.stop_listening(),
            Effect::StartDiscovery { .. } => {
                self.hear_each_other();
            }
            Effect::StopDiscovery => {
                one.forget(is_of_the_discovery);
                self.is_gone(index);
            }
            Effect::Connect(address) => self.dial(index, address),
            Effect::CloseConnection(connection) => one.transport.close(connection),
            Effect::Send {
                connection,
                message,
            } => {
                let of_control = matches!(message, Message::Probe(_) | Message::Progress { .. });
                one.said += usize::from(!of_control);
                one.transport.send(connection, message);
            }
            Effect::CheckCode { connection, code } => one.transport.check_code(connection, code),
            Effect::ExpectCode(connection) => one.transport.expect_code(connection),
            Effect::SendClipboard { connection, copied } => {
                one.transport.send_clipboard(connection, copied);
            }
            Effect::TakeClipboards(connection) => one.transport.take_clipboards(connection),
            Effect::RefuseClipboards(connection) => one.transport.refuse_clipboards(connection),
            Effect::WriteClipboard(contents) => one.pasted = Some(Copied::Whole(contents)),
            Effect::CheckWifi { check, connections } => {
                one.transport.check_wifi(check, connections);
            }
            Effect::StartInput => {
                one.watched.clear();
                one.end_capture();
                one.down.clear();
                replies.push_back(Msg::InputChecked(if one.system.refuses_input {
                    InputStatus::MissingAccessibility
                } else {
                    InputStatus::Allowed
                }));
            }
            Effect::StopInput => {
                one.forget(is_of_the_capture);
                one.captured_until = None;
                one.hand.clear();
                one.watched.clear();
                one.down.clear();
                one.watches_own_input = false;
            }
            Effect::WatchEdges(edges) => one.watched = edges,
            Effect::KeepCapture => {
                let until = now + millis(KEEP_FOR);
                one.captured_until = one.captured_until.map(|_| until);
            }
            Effect::ReleaseCapture | Effect::ReleaseCaptureTo { .. } => one.end_capture(),
            Effect::WatchOwnInput(watch) => one.watches_own_input = watch,
            Effect::Enter { .. } => one.put_in |= !one.is_blocked,
            Effect::Emulate(input) => one.emulate(input),
            Effect::ReleaseEmulated => one.down.clear(),
            Effect::ReadProgress { connection, probe } => replies.push_back(Msg::ProgressRead {
                connection,
                probe,
                put_in: std::mem::take(&mut one.put_in),
            }),
            Effect::CheckAirDrop => {
                let msg = Msg::AirDropChecked(one.system.airdrop);
                one.mailbox.push_back(msg);
            }
            Effect::CheckRemoteDesktop => {
                let read = one.system.remote_desktop.expect("it exists there");
                one.mailbox.push_back(Msg::RemoteDesktopChecked(read));
            }
            Effect::TurnOnRemoteDesktop => {
                let on = RemoteDesktopStatus::On;
                one.system.remote_desktop = Some(on);
                one.mailbox.push_back(Msg::RemoteDesktopTried(on));
            }
            Effect::Notify(notice) => one.tell(notice),
            _ => {}
        }
    }

    /// Reaches the computer that listens at the address, on the same network or over Tailscale, unless its own dials are
    /// kept back.
    fn dial(&mut self, index: usize, address: SocketAddr) {
        let system = &self.all[index].system;
        let (on, has_tailscale_on) = (system.on, system.has_tailscale_on);
        let answers = |other: &One| {
            if is_of_tailscale(address.ip()) {
                return has_tailscale_on && other.far_addresses().contains(&address);
            }
            let mut addresses = other.addresses().into_iter().skip(self.detour.into());
            other.system.on == on && addresses.any(|there| there == address)
        };
        let gets_through = self.in_vain != Some(index) && self.all.iter().any(answers);
        let one = &mut self.all[index];
        if gets_through {
            one.transport.connect(address);
        } else {
            let reason = "nobody answers".into();
            let missed = Event::Unreachable { address, reason };
            one.later.push((self.now + DIAL_PATIENCE, missed));
        }
    }

    /// Tailscale goes on or off on it. The connections over it end without a word.
    fn turn_tailscale(&mut self, index: usize, on: bool) {
        let one = &mut self.all[index];
        if std::mem::replace(&mut one.system.has_tailscale_on, on) == on {
            return;
        }
        // Those on their way to it too, which it has not heard of.
        let on_its_way = one.on_its_way.lock().expect("one thread");
        let stood = on_its_way.iter().filter_map(|event| match event {
            Event::Connected {
                connection,
                address,
                ..
            } => is_of_tailscale(address.ip()).then_some(*connection),
            _ => None,
        });
        let over_tailscale: Vec<_> = one.far.drain(..).chain(stood).collect();
        drop(on_its_way);
        for connection in over_tailscale {
            one.transport.close(connection);
        }
        one.tailscale_told_at = Some(self.now + TOLD_AFTER);
        for each in 0..self.all.len() {
            self.lose_closes(each);
        }
    }

    /// Whoever is told nearby is heard by the others that are, on the same network.
    fn hear_each_other(&mut self) {
        for index in 0..self.all.len() {
            for other in self.others(index) {
                let (one, other) = (&self.all[index], &self.all[other]);
                let is_there = one.is_told() && other.is_told();
                if is_there && one.system.on == other.system.on {
                    let heard = Msg::NearbyHeard(Nearby {
                        computer: other.computer.clone(),
                        addresses: other.addresses(),
                    });
                    self.all[index].mailbox.push_back(heard);
                }
            }
        }
    }

    fn is_gone(&mut self, index: usize) {
        let gone = self.id(index);
        for other in self.others(index) {
            let other = &mut self.all[other];
            if other.is_told() {
                other.mailbox.push_back(Msg::NearbyGone(gone.clone()));
            }
        }
    }

    pub(super) fn id(&self, index: usize) -> ComputerId {
        self.all[index].computer.id.clone()
    }

    fn settle_network(&mut self, index: usize) {
        let one = &mut self.all[index];
        let on = Some(network(one.system.on));
        one.mailbox.push_back(Msg::NetworkSettled(on));
    }

    /// The closes on their way to it do not come through.
    fn lose_closes(&mut self, index: usize) {
        let one = &mut self.all[index];
        let mut on_its_way = one.on_its_way.lock().expect("one thread");
        let is_close = |event: &Event| matches!(event, Event::Closed { .. });
        let (closes, rest): (VecDeque<_>, _) = on_its_way.drain(..).partition(is_close);
        *on_its_way = rest;
        let until = self.now + QUIET_LIMIT;
        one.later
            .extend(closes.into_iter().map(|close| (until, close)));
    }

    /// It is carried away: its connections end without a word, and the others hear it no more.
    fn go(&mut self, index: usize, on: u8) {
        let one = &mut self.all[index];
        if std::mem::replace(&mut one.system.on, on) == on {
            return;
        }
        for (connection, _) in &one.connections {
            one.transport.close(*connection);
        }
        for each in 0..self.all.len() {
            self.lose_closes(each);
        }
        self.is_gone(index);
        self.all[index].mailbox.push_back(Msg::NetworkLeft);
        self.settle_network(index);
    }

    fn start_again(&mut self, index: usize) {
        let one = &self.all[index];
        self.all[index] = One::new(index, &self.wire, one.kept.clone(), one.system);
        self.apply(index, Msg::Started);
    }

    /// Types the code that the computer which asks shows, or a wrong one.
    fn code_for(&self, index: usize, right: bool) -> Option<Msg> {
        let asked = self.all[index].state.snapshot().pairing?.computer.id;
        let mut all = self.all.iter();
        let there = all
            .find(|one| one.computer.id == asked)
            .expect("one of them");
        let shown = match status(&there.state.snapshot(), &self.id(index)) {
            Some(ComputerStatus::Waiting(code)) if right => code,
            _ => pairing_code(999_999),
        };
        Some(Msg::EnterPairingCode {
            computer: asked,
            code: shown,
            replacing: None,
        })
    }

    /// What its person does in the window, or in a terminal.
    fn do_there(&mut self, step: Step) {
        let count = self.all.len();
        let id = |other: usize| computer(other % count).id;
        let (index, done) = match step {
            Step::Place(at, other, cell) => {
                let computer = id(other);
                (at, vec![Msg::Place { computer, cell }])
            }
            Step::TypeCode(at, right) => (at, Vec::from_iter(self.code_for(at % count, right))),
            Step::Decline(at) => {
                let asks = self.all[at % count].state.snapshot().pairing;
                let declined = asks.map(|ask| Msg::DeclinePairing(ask.computer.id));
                (at, Vec::from_iter(declined))
            }
            Step::UndoPlace(at, other) => (at, vec![Msg::UndoPlace(id(other))]),
            Step::EndPairing(at, other) => (at, vec![Msg::EndPairing(id(other))]),
            Step::Ignore(at, other) => (at, vec![Msg::Ignore(id(other))]),
            Step::Restore(at, other) => (at, vec![Msg::Restore(id(other))]),
            Step::MoveTo(at, other, cell) => {
                let computer = id(other);
                (at, vec![Msg::Move { computer, cell }])
            }
            Step::TrustKey(at, other) => {
                let other = other % count;
                let key = ComputerKey::of(&computer(other), fingerprint(NUMBERS[other]));
                (at, vec![Msg::KeyPasted(Some(key)), Msg::TrustPastedKey])
            }
            _ => return,
        };
        let index = index % count;
        // A question covers the window until it is answered.
        let answers = matches!(
            step,
            Step::TypeCode(..) | Step::Decline(_) | Step::TrustKey(..)
        );
        if !answers && self.all[index].state.snapshot().pairing.is_some() {
            return;
        }
        // Nobody does two things faster than the network brings the first to the other computer.
        if self.did_something.contains(&index) {
            self.settle(100);
        }
        self.did_something.push(index);
        let one = &mut self.all[index];
        match step {
            Step::Ignore(_, other) => one.ignores.push(other % count),
            Step::Restore(_, other) => one.ignores.retain(|ignored| *ignored != other % count),
            _ => {}
        }
        one.mailbox.extend(done);
    }

    /// What is made of the network its person is on.
    fn do_with_places(&mut self, step: Step) {
        let count = self.all.len();
        let (Step::MakePlace(index)
        | Step::JoinPlace(index)
        | Step::ForgetNetwork(index)
        | Step::ForgetPlace(index, _)) = step
        else {
            return;
        };
        let one = &mut self.all[index % count];
        let snapshot = one.state.snapshot();
        let on = network(one.system.on);
        let place = |at: usize| snapshot.places.get(at).map(|place| place.id);
        let done = match step {
            Step::MakePlace(_) => Some(Msg::MakePlace {
                network: on,
                name: PlaceName::from_typed(&format!("Place {}", one.system.on)).expect("letters"),
                mark: snapshot.suggested_mark,
            }),
            Step::JoinPlace(_) => place(0).map(|place| Msg::JoinPlace { network: on, place }),
            Step::ForgetNetwork(_) => Some(Msg::ForgetNetwork(on)),
            Step::ForgetPlace(_, at) => place(at).map(Msg::ForgetPlace),
            _ => None,
        };
        one.mailbox.extend(done);
    }

    pub(super) fn take(&mut self, step: Step) {
        let count = self.all.len();
        let along = Along::MIDDLE;
        match step {
            Step::Pass(millis) => self.pass(millis),
            Step::Calm(millis) => self.settle(millis),
            Step::Arrive(index) => self.arrive(index % count),
            Step::Handle(index) => self.handle(index % count),

            Step::Cross(index, edge) => {
                let one = &mut self.all[index % count];
                if one.captured_until.is_none() && one.watched.contains(&edge) {
                    one.captured_until = Some(self.now + millis(KEEP_FOR));
                    one.mailbox.push_back(Msg::Crossed { edge, along });
                }
            }
            Step::Press(index, key) => self.all[index % count].press(key),
            Step::Move(index) => {
                let one = &mut self.all[index % count];
                if one.captured_until.is_some() {
                    let motion = Input::Motion { dx: 3.0, dy: 1.0 };
                    one.mailbox.push_back(Msg::Captured(motion));
                }
            }
            Step::ReleaseKeys(index) => self.all[index % count].end_capture(),
            Step::BringBack(index) => self.say(index, Msg::BringPointerBack),
            Step::Reach(index, edge) => {
                let one = &mut self.all[index % count];
                if one.captured_until.is_none() && one.watched.contains(&edge) {
                    one.mailbox.push_back(Msg::Reached { edge, along });
                }
            }
            Step::OwnInput(index) => {
                let one = &mut self.all[index % count];
                if std::mem::take(&mut one.watches_own_input) {
                    one.mailbox.push_back(Msg::OwnInput);
                }
            }
            Step::Block(index, blocked) => self.all[index % count].is_blocked = blocked,

            Step::StopSharing(index) => self.say(index, Msg::StopSharing),
            Step::StartSharing(index) => self.say(index, Msg::StartSharing),
            Step::NetworkLeft(index) => self.say(index, Msg::NetworkLeft),
            Step::NetworkSettled(index) => self.settle_network(index % count),
            Step::Cut(index, other) => {
                let one = &mut self.all[index % count];
                for (connection, number) in &one.connections {
                    if *number == NUMBERS[other % count] {
                        one.transport.close(*connection);
                    }
                }
            }
            Step::LoseCloses(index) => self.lose_closes(index % count),
            Step::Unheard(index) => self.is_gone(index % count),
            Step::Heard => self.hear_each_other(),
            Step::Restart(index) => {
                self.apply(index % count, Msg::Quit);
                self.start_again(index % count);
            }
            Step::Crash(index) => {
                self.all[index % count].transport.stop();
                for other in self.others(index % count) {
                    self.lose_closes(other);
                }
                self.start_again(index % count);
            }

            Step::Place(..)
            | Step::TypeCode(..)
            | Step::Decline(_)
            | Step::UndoPlace(..)
            | Step::EndPairing(..)
            | Step::Ignore(..)
            | Step::Restore(..)
            | Step::MoveTo(..)
            | Step::TrustKey(..) => self.do_there(step),

            Step::Go(index, on) => self.go(index % count, on),
            Step::AllGo(on) => (0..count).for_each(|index| self.go(index, on)),
            Step::MakePlace(_)
            | Step::JoinPlace(_)
            | Step::ForgetNetwork(_)
            | Step::ForgetPlace(..) => self.do_with_places(step),

            Step::Refuse(index, refuses) => {
                self.all[index % count].system.refuses_input = refuses;
            }
            Step::Tailscale(index, on) => self.turn_tailscale(index % count, on),
            Step::AirDrop(index, on) => {
                self.all[index % count].system.airdrop = if on {
                    Visibility::Discoverable
                } else {
                    Visibility::Hidden
                };
            }
            Step::RemoteDesktop(index, on) => {
                let set = if on {
                    RemoteDesktopStatus::On
                } else {
                    RemoteDesktopStatus::Off
                };
                let system = &mut self.all[index % count].system;
                system.remote_desktop = system.remote_desktop.map(|_| set);
            }
            Step::TurnOn(index, other) => {
                self.say(index, Msg::TurnOnRemoteDesktop(self.id(other % count)));
            }
        }
    }

    fn say(&mut self, index: usize, msg: Msg) {
        let count = self.all.len();
        self.all[index % count].mailbox.push_back(msg);
    }

    fn pass(&mut self, millis: u64) {
        self.now += millis;
        let now = self.now;
        for one in &mut self.all {
            if one.captured_until.is_some_and(|until| until <= now) {
                one.end_capture();
            }
            if one.tailscale_told_at.take_if(|at| *at <= now).is_some() {
                let told = one.tailscale();
                one.mailbox.push_back(told);
            }
            let due = one.later.extract_if(.., |(until, _)| *until <= now);
            let mut on_its_way = one.on_its_way.lock().expect("one thread");
            on_its_way.extend(due.map(|(_, event)| event));
        }
    }

    fn arrive(&mut self, index: usize) {
        let one = &mut self.all[index];
        let event = one.on_its_way.lock().expect("one thread").pop_front();
        match &event {
            Some(Event::Connected {
                connection,
                peer,
                address,
                ..
            }) => {
                if is_of_tailscale(address.ip()) {
                    one.far.push(*connection);
                }
                let mut numbers = NUMBERS.into_iter();
                let number = numbers.find(|number| fingerprint(*number) == peer.fingerprint);
                one.connections
                    .push((*connection, number.expect("one of them")));
            }
            Some(Event::Closed { connection }) => {
                one.connections.retain(|(known, _)| known != connection);
                one.far.retain(|known| known != connection);
            }
            _ => {}
        }
        one.mailbox.extend(event.map(Msg::from));
    }

    fn handle(&mut self, index: usize) {
        if let Some(msg) = self.all[index].mailbox.pop_front() {
            self.apply(index, msg);
        } else if self.all[index].wants_to_wake(self.now) {
            self.apply(index, Msg::Woke);
        }
    }

    /// Nobody does anything for `for_millis`, and all computers keep up.
    pub(super) fn settle(&mut self, for_millis: u64) {
        let until = self.now + for_millis;
        while self.now < until {
            // Enough for every answer to an answer. Past it, somebody still talks (`holds_in_the_end`).
            for _ in 0..300 {
                if !self.all.iter().any(|one| one.is_busy(self.now)) {
                    break;
                }
                for index in 0..self.all.len() {
                    self.arrive(index);
                    self.handle(index);
                }
            }
            let next = self.all.iter().filter_map(One::next).min().unwrap_or(until);
            self.pass(next.clamp(self.now + 1, until) - self.now);
        }
        self.did_something.clear();
    }

    /// Whether the computer at `index` was told where the other answers over Tailscale.
    pub(super) fn knows_the_way(&self, index: usize, other: usize) -> bool {
        let id = self.id(other);
        let mut ways = self.all[index].kept.ways.iter();
        ways.any(|kept| kept.computer == id)
    }

    /// The computer that a card or a connection of another one is about.
    pub(super) fn position(&self, id: &ComputerId) -> usize {
        let mut all = self.all.iter();
        all.position(|one| one.computer.id == *id)
            .expect("one of them")
    }
}
