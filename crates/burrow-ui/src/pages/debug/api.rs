//! Presentation transforms: what the core presented, as what the debug window draws.

use std::time::Duration;

use burrow_app::port::transport::KeyExchange;
use burrow_app::{ClipboardSize, ComputerStatus, LastClipboard, ListeningStatus, OnDesk, Snapshot};
use burrow_domain::Fingerprint;
use saseon::SharedString;

use crate::shared::text::whole_milliseconds;

use super::ui::{ComputerLink, DebugComputer, DebugFacts, DebugState};

pub(super) fn debug_state(snapshot: &Snapshot) -> DebugState {
    DebugState {
        computers: snapshot.desk.iter().filter_map(computer).collect(),
        facts: facts(snapshot),
    }
}

/// Every computer on the desk but this one, which the window has no line for.
fn computer(on_desk: &OnDesk) -> Option<DebugComputer> {
    let link = match on_desk.status {
        ComputerStatus::ThisComputer => return None,
        ComputerStatus::Connected => measured_link(&on_desk.round_trips),
        // Not paired yet, so nothing crosses to it: the debug window has no line of it to draw.
        ComputerStatus::Waiting(_) | ComputerStatus::Offline => ComputerLink::Offline,
    };
    Some(DebugComputer {
        name: SharedString::from(on_desk.computer.name.to_string()),
        link,
    })
}

/// The graph takes every round trip as it was measured, and the line the last one in whole milliseconds.
fn measured_link(round_trips: &[Duration]) -> ComputerLink {
    let Some(last) = round_trips.last() else {
        return ComputerLink::Measuring;
    };
    ComputerLink::Live {
        latency: format!("{} ms", whole_milliseconds(*last)).into(),
        samples: round_trips
            .iter()
            .map(|round_trip| round_trip.as_secs_f32() * 1000.)
            .collect(),
    }
}

fn facts(snapshot: &Snapshot) -> DebugFacts {
    DebugFacts {
        tls: snapshot.key_exchange.map(tls_text),
        port: match snapshot.listening {
            // The core listens only in its automatic range until the settings can choose a port.
            ListeningStatus::On(port) => Some(format!("{} auto", port.get()).into()),
            ListeningStatus::Off | ListeningStatus::Failed(_) => None,
        },
        // The service name is the discovery adapter's, and the core is not told it yet.
        mdns_service: None,
        layout_rev: None,
        in_control: None,
        last_clipboard: snapshot.last_clipboard.as_ref().map(clipboard_text),
        fingerprint: Some(fingerprint_text(snapshot.this_fingerprint)),
    }
}

fn clipboard_text(last: &LastClipboard) -> SharedString {
    let (bytes, suffix) = match last.size {
        ClipboardSize::Text { bytes } => (bytes, ""),
        ClipboardSize::Image { bytes } => (bytes, " image"),
        ClipboardSize::TooBig { bytes } => (bytes, " too big"),
    };
    format!("{} · {}{suffix}", last.from.name, size_text(bytes)).into()
}

fn size_text(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = KIB * KIB;
    if bytes < KIB {
        return format!("{bytes} B");
    }
    // Promote to MB when rounding to whole KB would produce 1024 KB.
    if bytes < MIB - KIB / 2 {
        return format!("{} KB", (bytes + KIB / 2) / KIB);
    }
    let tenths = (u128::from(bytes) * 10 + u128::from(MIB / 2)) / u128::from(MIB);
    format!("{}.{} MB", tenths / 10, tenths % 10)
}

fn tls_text(key_exchange: KeyExchange) -> SharedString {
    match key_exchange {
        KeyExchange::PostQuantum => "1.3 \u{b7} X25519MLKEM768".into(),
        KeyExchange::Classic => "1.3 \u{b7} X25519".into(),
    }
}

/// The bytes in capital hexadecimal, two digits each and a colon between, as the draft's sample is written.
fn fingerprint_text(fingerprint: Fingerprint) -> SharedString {
    fingerprint
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(":")
        .into()
}

#[cfg(test)]
mod tests {
    use burrow_app::port::transport::Peer;
    use burrow_app::{Connection, DiscoveryStatus, Sharing};
    use burrow_domain::{Arranger, Cell, PortNumber};
    use burrow_testkit::build::{computer, fingerprint, pairing_code};

    use super::*;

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

    /// This computer, a computer that is connected and one that is out of reach, in the desk's order.
    fn snapshot(listening: ListeningStatus, key_exchange: Option<KeyExchange>) -> Snapshot {
        Snapshot {
            this_computer: computer("this", "this-mac"),
            automatic_updates: burrow_app::AutomaticUpdates::default(),
            this_fingerprint: Fingerprint::from_sha256(std::array::from_fn(|at| at as u8)),
            whereabouts: burrow_testkit::build::at_home(),
            places: vec![burrow_testkit::build::home()],
            suggested_mark: burrow_domain::Mark::Ears,
            tailscale: None,
            elsewhere: Vec::new(),
            // The idle snapshot is a stopped computer; one that listens, or tried to, shares.
            sharing: match listening {
                ListeningStatus::Off => Sharing::Stopped,
                ListeningStatus::On(_) | ListeningStatus::Failed(_) => Sharing::On,
            },
            desk: vec![
                on_desk("thinkpad", "thinkpad", 1, ComputerStatus::Offline),
                on_desk("this", "this-mac", 2, ComputerStatus::ThisComputer),
                on_desk("desk", "desk-pc", 3, ComputerStatus::Connected),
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
                .map(|exchange| Connection {
                    remote_desktop: burrow_app::RemoteDesktopThere::NotSaid,
                    remote_desktop_certificate: burrow_app::CertificateThere::NotAsked,
                    input: burrow_app::InputStatus::Allowed,
                    peer: Peer {
                        fingerprint: fingerprint(2),
                        key_exchange: exchange,
                        code: pairing_code(482_913),
                    },
                    address: "192.168.0.40:24800"
                        .parse()
                        .expect("a test address is an IP and a port"),
                })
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

    fn text(fact: Option<&SharedString>) -> Option<&str> {
        fact.map(SharedString::as_str)
    }

    #[test]
    fn the_debug_window_lists_the_other_computers_on_the_desk_in_order() {
        let state = debug_state(&snapshot(on(24801), Some(KeyExchange::PostQuantum)));

        assert_eq!(
            state.computers,
            [
                DebugComputer {
                    name: "thinkpad".into(),
                    link: ComputerLink::Offline,
                },
                DebugComputer {
                    name: "desk-pc".into(),
                    link: ComputerLink::Measuring,
                },
            ]
        );
    }

    #[test]
    fn a_measured_computer_shows_its_round_trips() {
        let mut snapshot = snapshot(on(24801), Some(KeyExchange::PostQuantum));
        snapshot.desk[2].round_trips = vec![Duration::from_millis(2), Duration::from_millis(3)];

        let state = debug_state(&snapshot);

        assert_eq!(
            state.computers[1],
            DebugComputer {
                name: "desk-pc".into(),
                link: ComputerLink::Live {
                    latency: "3 ms".into(),
                    samples: vec![2.0, 3.0],
                },
            }
        );
    }

    #[test]
    fn the_debug_facts_show_the_port_the_key_exchange_and_the_fingerprint() {
        let facts = debug_state(&snapshot(on(24801), Some(KeyExchange::PostQuantum))).facts;

        assert_eq!(text(facts.port.as_ref()), Some("24801 auto"));
        assert_eq!(text(facts.tls.as_ref()), Some("1.3 \u{b7} X25519MLKEM768"));
        assert_eq!(
            text(facts.fingerprint.as_ref()),
            Some(
                "00:01:02:03:04:05:06:07:08:09:0A:0B:0C:0D:0E:0F:10:11:12:13:14:15:16:17:18:19:1A:1B:1C:1D:1E:1F"
            )
        );

        let classic = debug_state(&snapshot(on(24801), Some(KeyExchange::Classic))).facts;
        assert_eq!(text(classic.tls.as_ref()), Some("1.3 \u{b7} X25519"));
    }

    #[test]
    fn the_last_clipboard_says_where_it_came_from_and_how_big_it_was() {
        let mut snapshot = snapshot(on(24801), None);
        snapshot.last_clipboard = Some(LastClipboard {
            from: computer("studio", "studio-mac"),
            size: ClipboardSize::Text { bytes: 12 * 1024 },
        });
        assert_eq!(
            text(debug_state(&snapshot).facts.last_clipboard.as_ref()),
            Some("studio-mac · 12 KB")
        );
    }

    #[test]
    fn a_picture_says_so() {
        let mut snapshot = snapshot(on(24801), None);
        snapshot.last_clipboard = Some(LastClipboard {
            from: computer("studio", "studio-mac"),
            size: ClipboardSize::Image { bytes: 3_500_000 },
        });
        assert_eq!(
            text(debug_state(&snapshot).facts.last_clipboard.as_ref()),
            Some("studio-mac · 3.3 MB image")
        );
    }

    #[test]
    fn a_clipboard_too_big_says_so() {
        let mut snapshot = snapshot(on(24801), None);
        snapshot.last_clipboard = Some(LastClipboard {
            from: computer("desk", "desk-pc"),
            size: ClipboardSize::TooBig { bytes: 3_500_000 },
        });
        assert_eq!(
            text(debug_state(&snapshot).facts.last_clipboard.as_ref()),
            Some("desk-pc · 3.3 MB too big")
        );
    }

    #[test]
    fn sizes_read_as_bytes_kilobytes_and_megabytes() {
        for (bytes, expected) in [
            (0, "0 B"),
            (1, "1 B"),
            (1023, "1023 B"),
            (1024, "1 KB"),
            (1536, "2 KB"),
            (12 * 1024, "12 KB"),
            (1_048_063, "1023 KB"),
            (1_048_064, "1.0 MB"),
            (1_048_575, "1.0 MB"),
            (1_048_576, "1.0 MB"),
            (3_500_000, "3.3 MB"),
            (u64::MAX, "17592186044416.0 MB"),
        ] {
            assert_eq!(size_text(bytes), expected, "{bytes} bytes");
        }
    }

    #[test]
    fn facts_the_core_does_not_have_are_left_out() {
        let facts = debug_state(&snapshot(on(24801), Some(KeyExchange::PostQuantum))).facts;

        assert_eq!(text(facts.mdns_service.as_ref()), None);
        assert_eq!(text(facts.layout_rev.as_ref()), None);
        assert_eq!(text(facts.in_control.as_ref()), None);
        assert_eq!(text(facts.last_clipboard.as_ref()), None);

        let idle = debug_state(&snapshot(ListeningStatus::Off, None)).facts;
        assert_eq!(text(idle.tls.as_ref()), None);
        assert_eq!(text(idle.port.as_ref()), None);
    }
}
