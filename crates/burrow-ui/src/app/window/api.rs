//! Presentation transforms of the window: what the core presented, as what the toolbar draws.

use burrow_app::port::transport::KeyExchange;
use burrow_app::{ComputerStatus, InputStatus, ListeningStatus, Sharing, Snapshot};
use burrow_domain::Whereabouts;
use saseon::SharedString;

use super::toolbar_view::{Running, SharingState, ToolbarFacts};
use crate::shared::text::whole_milliseconds;

pub(crate) fn show_return_keys(snapshot: &Snapshot) -> bool {
    matches!(snapshot.in_control, burrow_app::InControl::Sending { .. })
}

/// The toolbar's sharing line and facts. It says only what the core has: the facts it does not know yet stay `None`.
pub(crate) fn sharing_state(snapshot: &Snapshot) -> SharingState {
    let others = snapshot
        .desk
        .iter()
        .filter(|on_desk| on_desk.status != ComputerStatus::ThisComputer);
    let (connected, on_desk) = others.fold((0, 0), |(connected, on_desk), other| {
        (
            connected + usize::from(other.status == ComputerStatus::Connected),
            on_desk + 1,
        )
    });
    let port = match snapshot.listening {
        ListeningStatus::On(port) => Some(port),
        ListeningStatus::Off | ListeningStatus::Failed(_) => None,
    };
    SharingState {
        running: match snapshot.sharing {
            Sharing::On => Running::On {
                said: said(snapshot, connected, on_desk),
            },
            Sharing::Stopped => Running::Off,
        },
        facts: ToolbarFacts {
            connected: Some(format!("{connected}/{on_desk}").into()),
            in_control: in_control(snapshot),
            latency: latency(snapshot),
            port: port.map(|port| port.get().to_string().into()),
            key_exchange: snapshot.key_exchange.map(key_exchange_text),
        },
    }
}

/// Where this computer is comes first: the desk, and whether anything is shared, follow from it.
fn said(snapshot: &Snapshot, connected: usize, on_desk: usize) -> SharedString {
    let here = match snapshot.whereabouts {
        Whereabouts::Between { .. } => return "The network changed".into(),
        Whereabouts::Outside { .. } => {
            return "Outside. Nothing is shared on this network".into();
        }
        Whereabouts::At { place, .. } => snapshot.places.iter().find(|named| named.id == place),
    };
    let here = here.map_or_default(|place| format!("At {}. ", place.name));
    format!("{here}Sharing with {connected} of {on_desk}").into()
}

/// Who is in control comes with sharing. Until then the fact says only that the OS has not let Burrow use the mouse and
/// keyboard yet: nobody can be in control here without it.
fn in_control(snapshot: &Snapshot) -> Option<SharedString> {
    match (&snapshot.sharing, &snapshot.input) {
        (
            Sharing::On,
            InputStatus::MissingBoth
            | InputStatus::MissingAccessibility
            | InputStatus::MissingInputMonitoring,
        ) => Some("No access".into()),
        (Sharing::On | Sharing::Stopped, _) => None,
    }
}

/// The slowest of the connected computers' last round trips: the toolbar shows the worst the desk has. None while none
/// is measured.
fn latency(snapshot: &Snapshot) -> Option<SharedString> {
    let slowest = snapshot
        .desk
        .iter()
        .filter(|on_desk| on_desk.status == ComputerStatus::Connected)
        .filter_map(|on_desk| on_desk.round_trips.last())
        .max()?;
    Some(format!("{} ms", whole_milliseconds(*slowest)).into())
}

fn key_exchange_text(key_exchange: KeyExchange) -> SharedString {
    match key_exchange {
        KeyExchange::PostQuantum => "ML-KEM".into(),
        KeyExchange::Classic => "X25519".into(),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use burrow_app::port::transport::{KeyExchange, Peer};
    use burrow_app::{Connection, DiscoveryStatus, OnDesk};
    use burrow_domain::{Arranger, Cell, PortNumber};
    use burrow_testkit::build::{computer, fingerprint, pairing_code};

    use super::*;

    #[test]
    fn only_the_sender_needs_the_return_keys() {
        use burrow_app::InControl;
        let mut desk = snapshot(Sharing::On, on(24801), None);
        assert!(!show_return_keys(&desk));
        desk.in_control = InControl::Sending {
            to: "desk-pc".into(),
        };
        assert!(show_return_keys(&desk));
        desk.in_control = InControl::Receiving {
            from: "desk-pc".into(),
        };
        assert!(!show_return_keys(&desk));
    }

    fn on_desk(key: &str, name: &str, column: u8, status: ComputerStatus) -> OnDesk {
        OnDesk {
            computer: computer(key, name),
            cell: Cell::new(column, 1).expect("a test cell is on the desk"),
            status,
            round_trips: Vec::new(),
            disagreement: None,
            arranger: Arranger::ThisComputer,
            ssh_host: None,
            namesake: None,
        }
    }

    fn connection(n: u8, key_exchange: KeyExchange) -> Connection {
        Connection {
            remote_desktop: burrow_app::RemoteDesktopThere::NotSaid,
            remote_desktop_certificate: burrow_app::CertificateThere::NotAsked,
            input: InputStatus::Allowed,
            peer: Peer {
                fingerprint: fingerprint(n),
                key_exchange,
                code: pairing_code(482_913),
            },
            address: "192.168.0.40:24800"
                .parse()
                .expect("a test address is an IP and a port"),
        }
    }

    /// This computer with one computer connected and one out of reach, sharing and listening as given.
    fn snapshot(
        sharing: Sharing,
        listening: ListeningStatus,
        key_exchange: Option<KeyExchange>,
    ) -> Snapshot {
        Snapshot {
            this_computer: computer("this", "this-mac"),
            automatic_updates: burrow_app::AutomaticUpdates::default(),
            this_fingerprint: fingerprint(1),
            whereabouts: burrow_testkit::build::at_home(),
            places: vec![burrow_testkit::build::home()],
            suggested_mark: burrow_domain::Mark::Ears,
            tailscale: None,
            elsewhere: Vec::new(),
            sharing,
            desk: vec![
                on_desk("this", "this-mac", 2, ComputerStatus::ThisComputer),
                on_desk("desk", "desk-pc", 3, ComputerStatus::Connected),
                on_desk("thinkpad", "thinkpad", 1, ComputerStatus::Offline),
            ],
            joins: Vec::new(),
            shelf: Vec::new(),
            notice: None,
            toast: None,
            pairing: None,
            trusting: None,
            pairing_over_ssh: None,
            last_clipboard: None,
            discovery: DiscoveryStatus::Looking,
            listening,
            connections: key_exchange
                .map(|exchange| connection(2, exchange))
                .into_iter()
                .collect(),
            key_exchange,
            input: burrow_app::InputStatus::Allowed,
            secure_desktop: None,
            airdrop_notice: false,
            in_control: burrow_app::InControl::Here,
        }
    }

    fn on(number: u16) -> ListeningStatus {
        ListeningStatus::On(PortNumber::new(number).expect("a test port is not 0"))
    }

    fn said(sharing: &SharingState) -> Option<&str> {
        match &sharing.running {
            Running::On { said } => Some(said),
            Running::Off => None,
        }
    }

    fn text(fact: Option<&SharedString>) -> Option<&str> {
        fact.map(SharedString::as_str)
    }

    #[test]
    fn a_computer_that_shares_shows_the_computers_connected_on_the_desk() {
        let snapshot = snapshot(Sharing::On, on(24801), Some(KeyExchange::PostQuantum));

        let sharing = sharing_state(&snapshot);

        assert_eq!(said(&sharing), Some("At Home. Sharing with 1 of 2"));
        assert_eq!(text(sharing.facts.connected.as_ref()), Some("1/2"));
        assert_eq!(text(sharing.facts.port.as_ref()), Some("24801"));
        assert_eq!(text(sharing.facts.key_exchange.as_ref()), Some("ML-KEM"));
    }

    #[test]
    fn a_stopped_computer_is_stopped_with_no_port() {
        let mut stopped = snapshot(Sharing::Stopped, ListeningStatus::Off, None);
        stopped.desk[1].status = ComputerStatus::Offline;

        let sharing = sharing_state(&stopped);

        assert_eq!(said(&sharing), None);
        assert_eq!(text(sharing.facts.connected.as_ref()), Some("0/2"));
        assert_eq!(text(sharing.facts.port.as_ref()), None);
        assert_eq!(text(sharing.facts.key_exchange.as_ref()), None);
    }

    #[test]
    fn sharing_stays_on_while_no_port_could_be_listened_on() {
        let no_port = ListeningStatus::Failed(burrow_app::port::transport::Error::NoFreePort(
            burrow_domain::PortRange::AUTO,
        ));

        let sharing = sharing_state(&snapshot(Sharing::On, no_port, None));

        assert!(said(&sharing).is_some());
        assert_eq!(text(sharing.facts.port.as_ref()), None);
    }

    #[test]
    fn a_classic_key_exchange_reads_x25519() {
        let sharing = sharing_state(&snapshot(
            Sharing::On,
            on(24801),
            Some(KeyExchange::Classic),
        ));

        assert_eq!(text(sharing.facts.key_exchange.as_ref()), Some("X25519"));
    }

    #[test]
    fn what_the_core_does_not_know_yet_is_left_out() {
        let sharing = sharing_state(&snapshot(
            Sharing::On,
            on(24801),
            Some(KeyExchange::PostQuantum),
        ));

        assert_eq!(text(sharing.facts.in_control.as_ref()), None);
        assert_eq!(text(sharing.facts.latency.as_ref()), None);
    }

    fn with_round_trips(mut snapshot: Snapshot, key: &str, millis: &[u64]) -> Snapshot {
        let on_desk = snapshot
            .desk
            .iter_mut()
            .find(|on_desk| on_desk.computer.id == computer(key, key).id)
            .expect("the computer is on the desk");
        on_desk.round_trips = millis.iter().copied().map(Duration::from_millis).collect();
        snapshot
    }

    #[test]
    fn the_latency_is_the_slowest_round_trip_on_the_desk() {
        let mut snapshot = snapshot(Sharing::On, on(24801), Some(KeyExchange::PostQuantum));
        snapshot
            .desk
            .push(on_desk("laptop", "laptop", 4, ComputerStatus::Connected));
        let snapshot = with_round_trips(snapshot, "desk", &[5, 2]);
        let snapshot = with_round_trips(snapshot, "laptop", &[4]);

        let sharing = sharing_state(&snapshot);

        // Each computer's last one counts: 2 ms and 4 ms.
        assert_eq!(text(sharing.facts.latency.as_ref()), Some("4 ms"));
    }

    #[test]
    fn a_computer_out_of_reach_does_not_set_the_latency() {
        let snapshot = with_round_trips(
            snapshot(Sharing::On, on(24801), Some(KeyExchange::PostQuantum)),
            "thinkpad",
            &[90],
        );

        let sharing = sharing_state(&snapshot);

        assert_eq!(text(sharing.facts.latency.as_ref()), None);
    }

    #[test]
    fn sharing_without_the_os_letting_burrow_use_the_mouse_and_keyboard_says_so_where_control_is_shown()
     {
        let mut snapshot = snapshot(Sharing::On, on(24801), None);
        assert_eq!(
            text(sharing_state(&snapshot).facts.in_control.as_ref()),
            None
        );

        snapshot.input = InputStatus::MissingAccessibility;
        assert_eq!(
            text(sharing_state(&snapshot).facts.in_control.as_ref()),
            Some("No access")
        );

        snapshot.sharing = Sharing::Stopped;
        assert_eq!(
            text(sharing_state(&snapshot).facts.in_control.as_ref()),
            None
        );
    }
}
