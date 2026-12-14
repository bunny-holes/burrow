use std::net::{Ipv4Addr, SocketAddr};

use burrow_app::port::transport::{ConnectionId, Direction, KeyExchange, Peer};
use burrow_app::{Effect, Msg, State, update};
use burrow_testkit::build::{at, computer, fingerprint, pairing_code};

#[test]
fn airdrop_notice_refreshes_only_while_supported_and_a_peer_is_connected() {
    check_refresh(false);
    check_refresh(true);
}

fn check_refresh(supported: bool) {
    let mut state = State::new(computer("local", "This computer"), fingerprint(1));
    if supported {
        state.enable_airdrop_checks();
    }
    let mut effects = Vec::new();
    let mut step = |state: &mut State, secs, msg| {
        effects.clear();
        let _ = update(state, at(secs), msg, &mut effects);
        effects.clone()
    };
    let connection = ConnectionId::new(4);
    let check = Effect::CheckAirDrop(vec![connection]);

    assert!(!step(&mut state, 0, Msg::Started).contains(&check));
    assert_eq!(
        step(
            &mut state,
            1,
            Msg::Connected {
                connection,
                peer: Peer {
                    fingerprint: fingerprint(2),
                    key_exchange: KeyExchange::PostQuantum,
                    code: pairing_code(123_456),
                },
                direction: Direction::Dialed,
                address: SocketAddr::from((Ipv4Addr::LOCALHOST, 24800)),
            },
        )
        .contains(&check),
        supported,
    );
    assert!(!step(&mut state, 2, Msg::Woke).contains(&check));
    assert_eq!(step(&mut state, 3, Msg::Woke).contains(&check), supported);

    let checked = |over_wifi, discoverable| Msg::AirDropChecked {
        over_wifi,
        discoverable,
    };
    for (wifi, discoverable) in [(false, true), (true, true), (true, false), (true, true)] {
        step(&mut state, 3, checked(wifi, discoverable));
        let visible = supported && wifi && discoverable;
        assert_eq!(state.snapshot().airdrop_notice, visible);
        assert_eq!(
            step(&mut state, 3, Msg::OpenAirDropSettings).contains(&Effect::OpenAirDropSettings),
            visible,
        );
    }

    step(&mut state, 4, Msg::ConnectionClosed(connection));
    assert!(!state.snapshot().airdrop_notice);
    assert!(!step(&mut state, 5, Msg::Woke).contains(&check));
}
