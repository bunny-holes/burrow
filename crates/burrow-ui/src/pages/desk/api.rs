//! Presentation transforms: what the core presented, as what the desk draws.

use burrow_app::port::commands::{Refusal, Trusted};
use burrow_app::port::remote;
use burrow_app::port::transport::{KeyExchange, Peer};
use burrow_app::remote_screen::There;
use burrow_app::{
    ComputerStatus, DeskJoin, Disagreement, Far, OnDesk, Reach, RemoteDesktopThere, SecureDesktop,
    Sharing, Snapshot, Toast,
};
use burrow_domain::{
    Arranger, Computer, ComputerId, ComputerName, OnShelf, Os, PAIRING_TRIES, RemoteDesktopStatus,
    Standing, Tailscale, Whereabouts,
};
use saseon::IconName;
use saseon::SharedString;

use crate::entities::notice::who;
use crate::shared::text::whole_milliseconds;

use super::ui::{
    AccessState, BoardCardState, BoardState, CardLook, ElsewhereState, FarGroup, FarState,
    InspectorState, JoinLook, JoinState, LockScreen, Namesake, NoticeState, OpenRemoteDesktop,
    OutsideCard, OutsideState, PairingAskState, PairingHintState, PermissionsState,
    RemoteDesktopAsk, RemoteDesktopOffer, RemoteDesktopState, RemoteDesktopSwitch, RemoveAsk,
    ShelfCardLook, ShelfCardState, ShelfState, SshAsk, SshOffer, TailscaleState, ToastNews,
    ToastState, TrustAsk,
};

/// This computer's permissions, whatever they are. While sharing is stopped nothing asks the system, so no answer stands.
pub(super) fn permissions_state(snapshot: &Snapshot) -> PermissionsState {
    PermissionsState {
        input: (snapshot.sharing == Sharing::On).then_some(snapshot.input),
    }
}

/// The other computers that can't be controlled, independently of which card is selected. Never show an unpaired
/// claim.
pub(super) fn access_state(snapshot: &Snapshot) -> Vec<AccessState> {
    let mut blocked = Vec::new();
    for card in &snapshot.desk {
        if card.status == ComputerStatus::Connected
            && let Some(connection) = snapshot
                .connections
                .iter()
                .find(|c| card.computer.id.is_fingerprint(c.peer.fingerprint))
            && !connection.input.controllable()
        {
            blocked.push(AccessState {
                computer: card.computer.name.to_string().into(),
                status: connection.input,
            });
        }
    }
    blocked
}

pub(super) fn shelf_state(snapshot: &Snapshot) -> ShelfState {
    ShelfState {
        cards: snapshot.shelf.iter().map(card_state).collect(),
    }
}

/// The board, with `chosen` in brackets: the computer the user chose, or this computer when none is chosen or the one
/// chosen left the desk.
pub(super) fn board_state(snapshot: &Snapshot, chosen: Option<&ComputerId>) -> BoardState {
    let chosen = chosen_on_desk(snapshot, chosen)
        .filter(|_| chosen_elsewhere(snapshot, chosen).is_none())
        .map(|on_desk| &on_desk.computer.id);
    BoardState {
        cards: snapshot
            .desk
            .iter()
            .map(|on_desk| board_card_state(snapshot, on_desk, chosen))
            .collect(),
        joins: snapshot.joins.iter().copied().map(join_state).collect(),
    }
}

/// The computer the inspector describes and the board brackets: the one chosen while it is on the desk, else this
/// computer, which always is.
fn chosen_on_desk<'a>(snapshot: &'a Snapshot, chosen: Option<&ComputerId>) -> Option<&'a OnDesk> {
    chosen
        .and_then(|chosen| {
            snapshot
                .desk
                .iter()
                .find(|on_desk| &on_desk.computer.id == chosen)
        })
        .or_else(|| {
            snapshot
                .desk
                .iter()
                .find(|on_desk| on_desk.computer.id == snapshot.this_computer.id)
        })
}

/// The computer the user chose, when it is not on the desk in sight. One of this desk that was taken along is both here
/// and elsewhere, and described as what it is here.
fn chosen_elsewhere<'a>(snapshot: &'a Snapshot, chosen: Option<&ComputerId>) -> Option<&'a Far> {
    let chosen = chosen?;
    let is_on_desk = |far: &&Far| {
        let mut desk = snapshot.desk.iter();
        desk.any(|on_desk| on_desk.computer.id == far.computer.id)
    };
    snapshot
        .elsewhere
        .iter()
        .find(|far| &far.computer.id == chosen)
        .filter(|far| !is_on_desk(far))
}

/// A computer other than this one, on the desk in sight or elsewhere.
fn another<'a>(snapshot: &'a Snapshot, id: &ComputerId) -> Option<&'a Computer> {
    let on_desk = snapshot.desk.iter().map(|on_desk| &on_desk.computer);
    let elsewhere = snapshot.elsewhere.iter().map(|far| &far.computer);
    on_desk
        .chain(elsewhere)
        .find(|computer| &computer.id == id && *id != snapshot.this_computer.id)
}

/// Whether a computer that is not here can be reached, and how, or why not.
fn reach_text(reach: Reach) -> (bool, SharedString) {
    match reach {
        Reach::Nearby => (true, "Nearby, on the shelf".into()),
        Reach::Tailscale { round_trip: None } => (true, "Tailscale".into()),
        Reach::Tailscale {
            round_trip: Some(round_trip),
        } => {
            let milliseconds = whole_milliseconds(round_trip);
            (true, format!("Tailscale \u{b7} {milliseconds} ms").into())
        }
        Reach::Silent => (false, "Not answering".into()),
        Reach::OutOfReach | Reach::NoWay => (false, "Not reachable".into()),
    }
}

/// On which desks a computer stands.
fn desks_text(snapshot: &Snapshot, computer: &ComputerId) -> SharedString {
    let desks: Vec<String> = snapshot
        .places
        .iter()
        .filter(|place| place.computers.iter().any(|there| &there.id == computer))
        .map(|place| place.name.to_string())
        .collect();
    match desks.as_slice() {
        [] => "On no desk".into(),
        [desk] => format!("On the {desk} desk").into(),
        _ => format!("On {} desks: {}", desks.len(), desks.join(", ")).into(),
    }
}

/// What stands in the board's room while this computer is at no place; none at one. Between two networks the desk of the
/// last place stays in sight.
pub(super) fn outside_state(
    snapshot: &Snapshot,
    chosen: Option<&ComputerId>,
) -> Option<OutsideState> {
    let why = match snapshot.whereabouts {
        Whereabouts::At { .. } | Whereabouts::Between { last: Some(_) } => return None,
        Whereabouts::Between { last: None } => "The network changed.",
        Whereabouts::Outside { .. } => match snapshot.tailscale {
            Some(Tailscale::Off) => "Tailscale is off on this computer.",
            Some(Tailscale::NotInstalled) => "Tailscale is not installed on this computer.",
            _ if snapshot.sharing != Sharing::On => "Sharing is stopped on this computer.",
            _ => "None of them answers.",
        },
    };
    let mut state = OutsideState {
        linked: Vec::new(),
        silent: Vec::new(),
        why: why.into(),
    };
    for far in &snapshot.elsewhere {
        let computer = &far.computer;
        let place = snapshot
            .places
            .iter()
            .find(|place| Some(place.id) == far.place);
        let linked = matches!(far.reach, Reach::Tailscale { .. });
        let card = OutsideCard {
            id: computer.id.clone(),
            name: computer.name.to_string().into(),
            os: computer.os,
            place: place.map(|place| (place.name.to_string().into(), place.mark)),
            reach: reach_text(far.reach).1,
            selected: chosen == Some(&computer.id),
            switch: remote_switch(snapshot, computer),
        };
        if linked {
            state.linked.push(card);
        } else {
            state.silent.push(card);
        }
    }
    Some(state)
}

/// At a place the panel lists the other computers. Outside they have the board, leaving this computer here.
pub(super) fn elsewhere_state(
    snapshot: &Snapshot,
    chosen: Option<&ComputerId>,
) -> Option<ElsewhereState> {
    if snapshot.whereabouts.place().is_none() {
        return Some(ElsewhereState::Outside {
            can_ask: matches!(
                snapshot.whereabouts,
                Whereabouts::Outside { network: Some(_) }
            ),
            name: snapshot.this_computer.name.to_string().into(),
            os: snapshot.this_computer.os,
            tailscale: tailscale_state(snapshot),
        });
    }
    let mut groups: Vec<FarGroup> = Vec::new();
    let places = snapshot.places.iter().map(Some).chain([None]);
    for place in places {
        let computers: Vec<FarState> = snapshot
            .elsewhere
            .iter()
            .filter(|far| far.place == place.map(|place| place.id))
            .map(|far| {
                let (is_reached, reach) = reach_text(far.reach);
                FarState {
                    id: far.computer.id.clone(),
                    name: far.computer.name.to_string().into(),
                    is_reached,
                    reach,
                    is_selected: chosen == Some(&far.computer.id),
                    switch: remote_switch(snapshot, &far.computer),
                }
            })
            .collect();
        if !computers.is_empty() {
            groups.push(FarGroup {
                place: place.map(|place| (place.name.to_string().into(), place.mark)),
                computers,
            });
        }
    }
    (!groups.is_empty() || snapshot.tailscale.is_some()).then(|| ElsewhereState::Computers {
        groups,
        tailscale: tailscale_state(snapshot),
    })
}

/// How the Tailscale on this computer is, and what that means for the computers elsewhere: why they cannot be reached, or
/// what is missing for those that are not yet. None where the system does not say.
fn tailscale_state(snapshot: &Snapshot) -> Option<TailscaleState> {
    let here = snapshot.tailscale?;
    let is_on = snapshot.sharing == Sharing::On;
    let is_at_a_place = matches!(
        snapshot.whereabouts,
        Whereabouts::At { .. } | Whereabouts::Between { last: Some(_) }
    );
    let goes_on = if is_on && is_at_a_place {
        " Sharing here goes on."
    } else {
        ""
    };
    let (status, note) = match here {
        Tailscale::On(_) if !is_on => (
            "On",
            "While sharing is stopped, other places can\u{2019}t be reached.".to_owned(),
        ),
        Tailscale::On(_) => {
            let not_met: Vec<&str> = snapshot
                .elsewhere
                .iter()
                .filter(|far| far.reach == Reach::NoWay)
                .map(|far| far.computer.name.as_str())
                .collect();
            let note = if not_met.is_empty() {
                "The way to computers at other places.".to_owned()
            } else {
                format!(
                    "Not found yet: {}. Have it at one place with this computer once, with Tailscale on both.",
                    not_met.join(", ")
                )
            };
            ("On", note)
        }
        Tailscale::Off => (
            "Off",
            format!("Until it is on, other places can\u{2019}t be reached.{goes_on}"),
        ),
        Tailscale::NotInstalled => (
            "Not installed",
            format!("Without it, other places can\u{2019}t be reached.{goes_on}"),
        ),
    };
    Some(TailscaleState {
        status: status.into(),
        note: note.into(),
        is_on: here.is_on(),
    })
}

fn join_state(desk_join: DeskJoin) -> JoinState {
    JoinState {
        from: desk_join.join.from(),
        toward: desk_join.join.toward(),
        look: if desk_join.live {
            JoinLook::Live {
                latency_ms: desk_join.round_trip.map(whole_milliseconds),
            }
        } else {
            JoinLook::Down
        },
    }
}

fn board_card_state(
    snapshot: &Snapshot,
    on_desk: &OnDesk,
    chosen: Option<&ComputerId>,
) -> BoardCardState {
    let computer = &on_desk.computer;
    let name = SharedString::from(computer.name.to_string());
    let arranged_here = on_desk.arranger == Arranger::ThisComputer;
    let disagrees = on_desk.disagreement.as_ref().map(|disagreement| {
        SharedString::from(format!(
            "Desks disagree: {}",
            disagreeing(snapshot, on_desk, disagreement).what
        ))
    });
    BoardCardState {
        id: computer.id.clone(),
        os: computer.os,
        cell: on_desk.cell,
        look: match on_desk.status {
            ComputerStatus::ThisComputer => CardLook::ThisComputer,
            ComputerStatus::Connected => CardLook::Connected,
            ComputerStatus::Waiting(code) => CardLook::Waiting(code),
            ComputerStatus::Offline => CardLook::Offline,
        },
        // Who is in control comes with the mouse and keyboard (slice 3); until then no card has the cursor.
        in_control: false,
        selected: Some(&computer.id) == chosen,
        // Of a pair, the computer that arranges is the one that placed the other: here, or the computer itself.
        arranged_on: (!arranged_here).then(|| name.clone()),
        // This computer stays in the middle of its own desk.
        movable: on_desk.status != ComputerStatus::ThisComputer && arranged_here,
        disagrees,
        name,
    }
}

/// How two desks disagree, in words: what is wrong, and what the person can do about it.
struct Disagreeing {
    what: String,
    fix: String,
}

/// The computer in the way, named so it is told from one of the same name it stands for: "another" at first, "the
/// other" after.
fn in_the_way(by: &ComputerName, like: &ComputerName) -> (String, String) {
    if by == like {
        (format!("another {by}"), format!("the other {by}"))
    } else {
        (by.to_string(), by.to_string())
    }
}

fn disagreeing(snapshot: &Snapshot, on_desk: &OnDesk, disagreement: &Disagreement) -> Disagreeing {
    let name = &on_desk.computer.name;
    match disagreement {
        // It arranges the two and puts this computer where, mirrored, another computer stands here.
        Disagreement::Here { by } => {
            let (first, again) = in_the_way(&by.name, name);
            Disagreeing {
                what: format!("{name} belongs where {first} stands"),
                fix: format!("Move or remove {again}, or move the two on {name}."),
            }
        }
        // This computer arranges the two, and on the other desk another computer stands where this one belongs.
        Disagreement::There { by } => {
            let (first, again) = in_the_way(by, &snapshot.this_computer.name);
            Disagreeing {
                what: format!("on {name}, {first} stands where this computer belongs"),
                fix: format!("Move or remove {again} there, or move {name} here."),
            }
        }
    }
}

/// The line under the board: the first computer placed here that waits for its code, and the code its user types
/// there; while none waits, the first pair whose desks disagree, and what settles it.
pub(super) fn pairing_hint_state(snapshot: &Snapshot) -> Option<PairingHintState> {
    let waiting = snapshot
        .desk
        .iter()
        .find_map(|on_desk| match on_desk.status {
            ComputerStatus::Waiting(code) => Some(PairingHintState::Code {
                name: SharedString::from(on_desk.computer.name.to_string()),
                code,
            }),
            ComputerStatus::ThisComputer | ComputerStatus::Connected | ComputerStatus::Offline => {
                None
            }
        });
    waiting.or_else(|| {
        snapshot.desk.iter().find_map(|on_desk| {
            let Disagreeing { what, fix } =
                disagreeing(snapshot, on_desk, on_desk.disagreement.as_ref()?);
            Some(PairingHintState::Disagreeing {
                said: SharedString::from(format!("Desks disagree: {what}. {fix}")),
            })
        })
    })
}

/// The computer that asks to pair, if one does, and what is said of the codes typed wrong for it.
pub(super) fn pairing_ask_state(snapshot: &Snapshot) -> Option<PairingAskState> {
    let ask = snapshot.pairing.as_ref()?;
    Some(PairingAskState {
        computer: ask.computer.id.clone(),
        name: SharedString::from(ask.computer.name.to_string()),
        namesake: ask.namesake.as_ref().map(|namesake| Namesake {
            computer: namesake.id.clone(),
            name: SharedString::from(namesake.name.to_string()),
        }),
        wrong: (ask.wrong > 0).then(|| {
            let left = PAIRING_TRIES.saturating_sub(ask.wrong);
            let tries = if left == 1 { "try" } else { "tries" };
            SharedString::from(format!("Wrong code. {left} {tries} left."))
        }),
    })
}

pub(super) fn toast_state(snapshot: &Snapshot) -> Option<ToastState> {
    let shown = snapshot.toast.as_ref()?;
    let news = match &shown.toast {
        Toast::Declined(computer) => ToastNews::Declined {
            name: SharedString::from(computer.name.to_string()),
        },
        Toast::KeyCopied => said(
            IconName::Copy,
            "This computer's key is copied.",
            ["Key copied".into()],
        ),
        Toast::NotAKey => said(
            IconName::Warn,
            "The clipboard holds no Burrow key.",
            ["No key on the clipboard".into()],
        ),
        Toast::Trusted { computer, how } => {
            let name = computer.name.to_string();
            let say = match how {
                Trusted::AlreadyOnDesk => format!("{name} is on this desk already."),
                Trusted::Placed(_) | Trusted::Followed(_) => {
                    format!("{name} is trusted. It pairs once {name} trusts this computer too.")
                }
            };
            let what = if *how == Trusted::AlreadyOnDesk {
                "on the desk already"
            } else {
                "trusted"
            };
            said(IconName::Lock, say, [name, what.to_owned()])
        }
        Toast::PairedOverSsh { computer, host } => {
            let name = computer.name.to_string();
            said(
                IconName::Link,
                format!("{name} and this computer trust each other, through SSH to {host}."),
                [name, "paired over SSH".to_owned()],
            )
        }
        Toast::RemoteDesktopNotOn(computer) => {
            let name = &computer.name;
            said(
                IconName::Warn,
                format!(
                    "Remote Desktop to {name} is still not on. Turn it on in Windows Settings there."
                ),
                [name.to_string(), "Remote Desktop not on".into()],
            )
        }
        Toast::Refused(refusal) => refused(refusal),
    };
    Some(ToastState {
        number: shown.number,
        news,
    })
}

fn said<const N: usize>(icon: IconName, say: impl Into<String>, parts: [String; N]) -> ToastNews {
    ToastNews::Said {
        icon,
        say: SharedString::from(say.into()),
        parts: parts.into_iter().map(SharedString::from).collect(),
    }
}

/// Why a key was not trusted, in a toast's few words, and whole for a screen reader.
fn refused(refusal: &Refusal) -> ToastNews {
    match refusal {
        Refusal::OwnKey => said(
            IconName::Warn,
            "That is this computer's own key. Paste it on the other computer.",
            ["This computer's own key".into()],
        ),
        Refusal::Outside => said(
            IconName::Warn,
            "This computer is at no place, so it has no desk to put another on. Make this network a place first.",
            ["At no place".into()],
        ),
        Refusal::DeskFull => said(
            IconName::Warn,
            "The desk is full. Take a computer off it first.",
            ["Desk full".into()],
        ),
        Refusal::Busy { host } => said(
            IconName::Warn,
            format!("Burrow is pairing over SSH with {host} already."),
            [format!("Pairing with {host}")],
        ),
        Refusal::ReachedItself { host } => said(
            IconName::Warn,
            format!("SSH to {host} reached this computer itself. Nothing was trusted."),
            [host.to_string(), "this computer".into()],
        ),
        Refusal::NotTheCard { host, card } => said(
            IconName::Warn,
            format!(
                "The Burrow at {host} has another key than {card} on the network. Nothing was trusted."
            ),
            [host.to_string(), format!("not {card}'s key")],
        ),
        Refusal::NoHost { card } => said(
            IconName::Warn,
            format!("No Host in the SSH config is named {card}."),
            [format!("No SSH host for {card}")],
        ),
        Refusal::Remote {
            host,
            error,
            trusted_here,
        } => {
            let (short, why) = remote_words(host, error);
            let mut parts = vec![host.to_string(), short.to_owned()];
            let rest = match trusted_here {
                Some(computer) => {
                    parts.push(format!("{} trusted here", computer.name));
                    format!(
                        "{} is trusted here; paste this computer's key on it too.",
                        computer.name
                    )
                }
                None => "Nothing was trusted.".to_owned(),
            };
            ToastNews::Said {
                icon: IconName::Warn,
                say: SharedString::from(format!("{why} {rest}")),
                parts: parts.into_iter().map(SharedString::from).collect(),
            }
        }
    }
}

/// What went wrong over SSH: a few words for the toast, and the sentence.
fn remote_words(host: &remote::Host, error: &remote::Error) -> (&'static str, String) {
    match error {
        remote::Error::NoSsh => (
            "no ssh here",
            "This computer has no ssh command.".to_owned(),
        ),
        remote::Error::SignIn(said) => (
            "SSH sign-in failed",
            format!(
                "SSH could not sign in to {host} without asking: {}. Run ssh {host} once in a terminal.",
                said.trim_end_matches('.')
            ),
        ),
        remote::Error::NoBurrow => (
            "no burrow there",
            format!("{host} has no burrow command on its PATH."),
        ),
        remote::Error::NotRunning => (
            "Burrow not running",
            format!("Burrow is not running on {host}. Open it there first."),
        ),
        remote::Error::Refused(said) => ("said no", format!("Burrow on {host} said: {said}")),
        remote::Error::Failed(said) => (
            "SSH failed",
            format!("SSH to {host} failed: {}.", said.trim_end_matches('.')),
        ),
    }
}

/// A key as the inspector shows it: four lines of four groups of four hex digits.
fn key_lines(id: &ComputerId) -> [SharedString; 4] {
    let digits: Vec<char> = id.as_str().chars().collect();
    let mut lines: [SharedString; 4] = Default::default();
    for (line, chunk) in lines.iter_mut().zip(digits.chunks(16)) {
        let groups: Vec<String> = chunk
            .chunks(4)
            .map(|group| group.iter().collect())
            .collect();
        *line = SharedString::from(groups.join(" "));
    }
    lines
}

/// What Pair over SSH offers for a computer on the desk; none for this computer and for one paired now.
fn ssh_offer(snapshot: &Snapshot, on_desk: &OnDesk) -> Option<SshOffer> {
    if matches!(
        on_desk.status,
        ComputerStatus::ThisComputer | ComputerStatus::Connected
    ) {
        return None;
    }
    Some(match (&snapshot.pairing_over_ssh, &on_desk.ssh_host) {
        (Some(running), _) => SshOffer::Running {
            host: SharedString::from(running.to_string()),
        },
        (None, Some(host)) => SshOffer::Ready {
            host: SharedString::from(host.to_string()),
        },
        (None, None) => SshOffer::NoHost,
    })
}

/// What the user is asked before Burrow pairs a computer over SSH: which host it runs `ssh` to, that SSH asks nothing,
/// and the computer of the same name it replaces, if one is on the desk. None while it cannot start.
pub(super) fn ssh_ask(snapshot: &Snapshot, computer: &ComputerId) -> Option<SshAsk> {
    let on_desk = snapshot
        .desk
        .iter()
        .find(|on_desk| &on_desk.computer.id == computer)?;
    let SshOffer::Ready { host } = ssh_offer(snapshot, on_desk)? else {
        return None;
    };
    let name = &on_desk.computer.name;
    let replacing = on_desk
        .namesake
        .as_ref()
        .map_or_else(String::new, |namesake| {
            format!(
                " {name} takes the place of the {} already on this desk, under an old key.",
                namesake.name
            )
        });
    let detail = format!(
        "Burrow runs ssh {host} with your SSH config and keys, and the two Burrows swap keys. SSH asks nothing here, so \
         sign in to {host} once in a terminal first.{replacing}"
    );
    Some(SshAsk {
        computer: computer.clone(),
        title: SharedString::from(format!("Pair with {name} over SSH?")),
        detail: SharedString::from(detail),
        yes: SharedString::from("Pair"),
        replace: on_desk.namesake.is_some(),
    })
}

/// What the user is asked about a pasted key before it is trusted: whose it is and the key itself, to compare with
/// what that computer shows.
pub(super) fn trust_ask(snapshot: &Snapshot) -> Option<TrustAsk> {
    let asked = snapshot.trusting.as_ref()?;
    let name = &asked.key.name;
    let id = ComputerId::from_fingerprint(asked.key.fingerprint);
    let replacing = asked
        .namesake
        .as_ref()
        .map_or_else(String::new, |namesake| {
            format!(
                " It takes the place of the {} already on this desk, under an old key.",
                namesake.name
            )
        });
    let detail = format!(
        "Key {}. Trust it only if {name} shows the same key.{replacing}",
        key_lines(&id).join(" ")
    );
    Some(TrustAsk {
        title: SharedString::from(format!("Trust {name}?")),
        detail: SharedString::from(detail),
        yes: SharedString::from("Trust"),
    })
}

/// The inspector describes the chosen computer: where its connection reaches it, and how that is protected. This
/// computer does not know its own address, and never comes off its desk.
pub(super) fn inspector_state(snapshot: &Snapshot, chosen: Option<&ComputerId>) -> InspectorState {
    if let Some(far) = chosen_elsewhere(snapshot, chosen) {
        let is_linked = matches!(far.reach, Reach::Tailscale { .. });
        let connection = snapshot
            .connections
            .iter()
            .find(|connection| far.computer.id.is_fingerprint(connection.peer.fingerprint))
            .filter(|_| is_linked);
        return InspectorState {
            name: SharedString::from(far.computer.name.to_string()),
            os: far.computer.os,
            address: connection
                .map(|connection| SharedString::from(connection.address.ip().to_string())),
            encryption: connection.map(|connection| encryption_text(connection.peer)),
            note: Some(desks_text(snapshot, &far.computer.id)),
            lock_screen: None,
            removable: true,
            key: key_lines(&far.computer.id),
            ssh: None,
        };
    }
    let Some(on_desk) = chosen_on_desk(snapshot, chosen) else {
        let computer = &snapshot.this_computer;
        return InspectorState {
            name: SharedString::from(computer.name.to_string()),
            os: computer.os,
            address: None,
            encryption: None,
            note: None,
            lock_screen: lock_screen(snapshot),
            removable: false,
            key: key_lines(&computer.id),
            ssh: None,
        };
    };
    let computer = &on_desk.computer;
    let connection = snapshot
        .connections
        .iter()
        .find(|connection| computer.id.is_fingerprint(connection.peer.fingerprint));
    let paired = on_desk.status == ComputerStatus::Connected;
    InspectorState {
        name: SharedString::from(computer.name.to_string()),
        os: computer.os,
        address: connection
            .map(|connection| SharedString::from(connection.address.ip().to_string())),
        // Only a paired computer's link is secured for what crosses it; TLS is always 1.3.
        encryption: connection
            .filter(|_| paired)
            .map(|connection| encryption_text(connection.peer)),
        note: (on_desk.arranger == Arranger::Other)
            .then(|| SharedString::from(format!("Arranged on {}", computer.name))),
        lock_screen: lock_screen(snapshot)
            .filter(|_| on_desk.status == ComputerStatus::ThisComputer),
        removable: on_desk.status != ComputerStatus::ThisComputer,
        key: key_lines(&computer.id),
        ssh: ssh_offer(snapshot, on_desk),
    }
}

fn encryption_text(peer: Peer) -> SharedString {
    match peer.key_exchange {
        KeyExchange::PostQuantum => "TLS 1.3 \u{b7} ML-KEM",
        KeyExchange::Classic => "TLS 1.3 \u{b7} X25519",
    }
    .into()
}

/// Who can use the lock screen of this computer, where whoever installed Burrow chose.
fn lock_screen(snapshot: &Snapshot) -> Option<LockScreen> {
    let (short, whole) = match snapshot.secure_desktop? {
        SecureDesktop::Open => (
            "Lock screen open to others",
            "Other computers can use the lock screen, the sign-in screen and elevation prompts here.",
        ),
        SecureDesktop::Shut => (
            "Lock screen shut to others",
            "Only whoever is at this computer can use the lock screen, the sign-in screen and elevation prompts.",
        ),
    };
    Some(LockScreen {
        short: short.into(),
        whole: whole.into(),
    })
}

/// Remote Desktop to the chosen computer, when that is another one with Windows: only Windows takes it. None too in the
/// moment before a computer just paired says how it is.
pub(super) fn remote_desktop_state(
    snapshot: &Snapshot,
    chosen: Option<&ComputerId>,
) -> Option<RemoteDesktopState> {
    let computer = another(snapshot, chosen?).filter(|computer| computer.os == Os::Windows)?;
    let name = &computer.name;
    let (heading, help, switch) = match remote_desktop_there(snapshot, &computer.id) {
        None => (
            "Remote Desktop",
            format!("Whether it is on shows once {name} is connected."),
            None,
        ),
        Some(RemoteDesktopThere::NotSaid) => return None,
        Some(RemoteDesktopThere::TurningOn) => (
            "Remote Desktop is off",
            format!("{name} is turning it on."),
            Some(RemoteDesktopSwitch::TurningOn),
        ),
        Some(RemoteDesktopThere::Said(status)) => match status {
            RemoteDesktopStatus::On => (
                "Remote Desktop is on",
                format!(
                    "{name} takes Remote Desktop connections. Sign in with an account of {name} that has a password."
                ),
                Some(RemoteDesktopSwitch::Open),
            ),
            RemoteDesktopStatus::Off => (
                "Remote Desktop is off",
                format!("{name} takes no Remote Desktop connections."),
                Some(RemoteDesktopSwitch::TurnOn),
            ),
            RemoteDesktopStatus::HeldOff => (
                "Remote Desktop is off",
                format!(
                    "An administrator\u{2019}s policy on {name} holds it off, so Burrow can\u{2019}t turn it on."
                ),
                None,
            ),
            RemoteDesktopStatus::NoHost => (
                "No Remote Desktop",
                format!("{name} has Windows Home, which takes no Remote Desktop connections."),
                None,
            ),
            RemoteDesktopStatus::Unreadable => (
                "Remote Desktop",
                format!("Burrow on {name} could not read whether it is on."),
                None,
            ),
        },
    };
    Some(RemoteDesktopState {
        heading: SharedString::from(heading),
        help: SharedString::from(help),
        switch,
    })
}

/// Windows computers connected on the desk. Elsewhere has its own buttons, and the inspector has the chosen one's.
pub(super) fn remote_desktop_offers(
    snapshot: &Snapshot,
    chosen: Option<&ComputerId>,
) -> Vec<RemoteDesktopOffer> {
    if snapshot.whereabouts.place().is_none() {
        return Vec::new();
    }
    snapshot
        .desk
        .iter()
        .filter(|on_desk| on_desk.status == ComputerStatus::Connected)
        .map(|on_desk| &on_desk.computer)
        .filter(|computer| Some(&computer.id) != chosen)
        .filter_map(|computer| {
            let switch = remote_switch(snapshot, computer)?;
            Some(RemoteDesktopOffer {
                computer: computer.id.clone(),
                name: computer.name.to_string().into(),
                switch,
            })
        })
        .collect()
}

fn remote_switch(snapshot: &Snapshot, computer: &Computer) -> Option<RemoteDesktopSwitch> {
    if computer.os != Os::Windows {
        return None;
    }
    Some(match remote_desktop_there(snapshot, &computer.id)? {
        RemoteDesktopThere::Said(RemoteDesktopStatus::On) => RemoteDesktopSwitch::Open,
        RemoteDesktopThere::Said(RemoteDesktopStatus::Off) => RemoteDesktopSwitch::TurnOn,
        RemoteDesktopThere::TurningOn => RemoteDesktopSwitch::TurningOn,
        RemoteDesktopThere::NotSaid
        | RemoteDesktopThere::Said(
            RemoteDesktopStatus::HeldOff
            | RemoteDesktopStatus::NoHost
            | RemoteDesktopStatus::Unreadable,
        ) => return None,
    })
}

/// What a paired computer said of Remote Desktop to it; none while it is connected neither nearby nor over Tailscale.
fn remote_desktop_there(snapshot: &Snapshot, computer: &ComputerId) -> Option<RemoteDesktopThere> {
    let is_nearby = snapshot.desk.iter().any(|on_desk| {
        &on_desk.computer.id == computer && on_desk.status == ComputerStatus::Connected
    });
    let is_linked = snapshot
        .elsewhere
        .iter()
        .any(|far| &far.computer.id == computer && matches!(far.reach, Reach::Tailscale { .. }));
    if !is_nearby && !is_linked {
        return None;
    }
    snapshot
        .connections
        .iter()
        .find(|connection| computer.is_fingerprint(connection.peer.fingerprint))
        .map(|connection| connection.remote_desktop)
}

/// The computer whose screen the user opens, with what the desk knows of it. None once Remote Desktop to it is not on.
pub(super) fn open_remote_desktop(
    snapshot: &Snapshot,
    computer: &ComputerId,
) -> Option<OpenRemoteDesktop> {
    let opened = another(snapshot, computer)?;
    let is_on = remote_desktop_there(snapshot, computer)?
        == RemoteDesktopThere::Said(RemoteDesktopStatus::On);
    is_on.then(|| OpenRemoteDesktop {
        computer: opened.clone(),
        there: There::of(snapshot, computer),
    })
}

/// What the user is asked before Remote Desktop to a computer is turned on: what it opens, and to whom. None once it
/// is not off any more.
pub(super) fn remote_desktop_ask(
    snapshot: &Snapshot,
    computer: &ComputerId,
) -> Option<RemoteDesktopAsk> {
    if remote_desktop_there(snapshot, computer)?
        != RemoteDesktopThere::Said(RemoteDesktopStatus::Off)
    {
        return None;
    }
    let name = &another(snapshot, computer)?.name;
    Some(RemoteDesktopAsk {
        computer: computer.clone(),
        title: SharedString::from(format!("Turn on Remote Desktop to {name}?")),
        detail: SharedString::from(format!(
            "Any device on its network can then try to sign in to {name}, with an account of {name} that has a \
             password. Turn it off again in Windows Settings there."
        )),
        yes: SharedString::from("Turn on"),
    })
}

/// What the user is asked before a computer comes off the desk, as the draft asks it: one that arranges the two ends
/// the pairing on both, and one not heard nearby is trusted no more and does not wait on the shelf. None for this
/// computer, or one not on the desk.
pub(super) fn remove_ask(snapshot: &Snapshot, computer: &ComputerId) -> Option<RemoveAsk> {
    if let Some(far) = chosen_elsewhere(snapshot, Some(computer)) {
        let name = &far.computer.name;
        return Some(RemoveAsk {
            computer: computer.clone(),
            title: format!("End pairing with {name}?").into(),
            detail: "It comes off the desk of every place. Pairing again starts with a new code."
                .into(),
            yes: "End pairing".into(),
            everywhere: true,
        });
    }
    let on_desk = snapshot
        .desk
        .iter()
        .find(|on_desk| &on_desk.computer.id == computer)
        .filter(|on_desk| on_desk.status != ComputerStatus::ThisComputer)?;
    let name = &on_desk.computer.name;
    let ends_pairing = on_desk.arranger == Arranger::Other;
    let connected = matches!(
        on_desk.status,
        ComputerStatus::Connected | ComputerStatus::Waiting(_)
    );
    let heard = snapshot
        .shelf
        .iter()
        .any(|on_shelf| &on_shelf.nearby.computer.id == computer);
    let detail = if ends_pairing && connected {
        format!("It comes off the desk here and on {name}. Pairing again starts with a new code.")
    } else if heard {
        "It goes back to the shelf, where it can be placed again.".to_owned()
    } else {
        "It is not heard nearby, so it leaves the desk and is trusted no more.".to_owned()
    };
    Some(RemoveAsk {
        computer: computer.clone(),
        title: SharedString::from(if ends_pairing {
            format!("End pairing with {name}?")
        } else {
            format!("Remove {name}?")
        }),
        detail: SharedString::from(detail),
        yes: SharedString::from(if ends_pairing {
            "End pairing"
        } else {
            "Remove"
        }),
        everywhere: false,
    })
}

pub(super) fn notice_state(snapshot: &Snapshot) -> Option<NoticeState> {
    let shown = snapshot.notice.as_ref()?;
    Some(NoticeState {
        number: shown.number,
        who: SharedString::from(who(&shown.notice)),
        several: shown.notice.others > 0,
        kind: shown.notice.kind,
    })
}

fn card_state(on_shelf: &OnShelf) -> ShelfCardState {
    let computer = &on_shelf.nearby.computer;
    ShelfCardState {
        id: computer.id.clone(),
        name: SharedString::from(computer.name.to_string()),
        os: computer.os,
        look: match on_shelf.standing {
            Standing::New => ShelfCardLook::New,
            Standing::Ignored => ShelfCardLook::Ignored,
            Standing::Placed => ShelfCardLook::Placed,
        },
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use burrow_app::{
        CertificateThere, Connection, DiscoveryStatus, InputStatus, ListeningStatus, PairingAsk,
        WindowNotice, WindowToast,
    };
    use burrow_domain::{Cell, Computer, Desk, Notice, NoticeKind, Os, PairingCode, Toward};
    use burrow_testkit::build::{
        computer, computer_with_fingerprint, fingerprint, id, ignored, pairing_code, placed,
        tailscale_on, waiting,
    };

    use super::*;

    fn snapshot_with(shelf: Vec<OnShelf>) -> Snapshot {
        Snapshot {
            this_computer: computer("this", "this-mac"),
            automatic_updates: burrow_app::AutomaticUpdates::default(),
            this_fingerprint: fingerprint(1),
            whereabouts: burrow_testkit::build::at_home(),
            places: vec![burrow_testkit::build::home()],
            suggested_mark: burrow_domain::Mark::Ears,
            tailscale: None,
            elsewhere: Vec::new(),
            sharing: Sharing::On,
            desk: vec![OnDesk {
                computer: computer("this", "this-mac"),
                cell: Cell::MIDDLE,
                status: ComputerStatus::ThisComputer,
                round_trips: Vec::new(),
                disagreement: None,
                arranger: Arranger::ThisComputer,
                ssh_host: None,
                namesake: None,
            }],
            joins: Vec::new(),
            shelf,
            notice: None,
            toast: None,
            pairing: None,
            trusting: None,
            pairing_over_ssh: None,
            last_clipboard: None,
            discovery: DiscoveryStatus::Looking,
            listening: ListeningStatus::Off,
            connections: Vec::new(),
            key_exchange: None,
            input: burrow_app::InputStatus::Allowed,
            secure_desktop: None,
            airdrop_notice: false,
            in_control: burrow_app::InControl::Here,
        }
    }

    #[test]
    fn a_shelf_shows_each_computer_heard_in_order() {
        let mut pi = waiting("pi", "pi-zero");
        pi.nearby.computer.os = Os::Linux;
        let air = waiting("air", "air-13");
        let snapshot = snapshot_with(vec![air.clone(), pi.clone()]);

        let shelf = shelf_state(&snapshot);

        assert_eq!(
            shelf.cards,
            vec![
                ShelfCardState {
                    id: air.nearby.computer.id,
                    name: "air-13".into(),
                    os: Os::Mac,
                    look: ShelfCardLook::New,
                },
                ShelfCardState {
                    id: pi.nearby.computer.id,
                    name: "pi-zero".into(),
                    os: Os::Linux,
                    look: ShelfCardLook::New,
                },
            ]
        );
    }

    #[test]
    fn an_ignored_computer_looks_ignored() {
        let snapshot = snapshot_with(vec![waiting("air", "air-13"), ignored("pi", "pi-zero")]);

        let looks: Vec<_> = shelf_state(&snapshot)
            .cards
            .iter()
            .map(|card| card.look)
            .collect();

        assert_eq!(looks, [ShelfCardLook::New, ShelfCardLook::Ignored]);
    }

    #[test]
    fn the_board_shows_this_computer_selected_in_its_cell() {
        let snapshot = snapshot_with(Vec::new());
        let this_computer = snapshot.this_computer.clone();

        let board = board_state(&snapshot, None);

        assert_eq!(
            board.cards,
            vec![BoardCardState {
                id: this_computer.id,
                name: "this-mac".into(),
                os: Os::Mac,
                cell: Cell::MIDDLE,
                look: CardLook::ThisComputer,
                in_control: false,
                selected: true,
                arranged_on: None,
                movable: false,
                disagrees: None,
            }]
        );
    }

    fn the_code() -> PairingCode {
        pairing_code(482_913)
    }

    fn with_air(status: ComputerStatus, arranger: Arranger) -> Snapshot {
        let mut snapshot = snapshot_with(Vec::new());
        snapshot.desk.push(OnDesk {
            computer: computer("air", "air-13"),
            cell: Cell::new(3, 1).expect("on the board"),
            status,
            round_trips: Vec::new(),
            disagreement: None,
            arranger,
            ssh_host: None,
            namesake: None,
        });
        snapshot
    }

    #[test]
    fn a_computer_placed_here_moves_here_and_one_arranged_there_does_not() {
        let here = &board_state(
            &with_air(ComputerStatus::Connected, Arranger::ThisComputer),
            None,
        )
        .cards[1];
        let there =
            &board_state(&with_air(ComputerStatus::Connected, Arranger::Other), None).cards[1];

        assert!(here.movable);
        assert_eq!(here.arranged_on, None);
        assert!(!there.movable);
        assert_eq!(there.arranged_on.as_deref(), Some("air-13"));
    }

    #[test]
    fn this_computer_does_not_move() {
        let board = board_state(&snapshot_with(Vec::new()), None);

        assert!(!board.cards[0].movable);
        assert_eq!(board.cards[0].arranged_on, None);
    }

    #[test]
    fn a_computer_that_waits_shows_its_code_on_its_card_and_under_the_board() {
        let snapshot = with_air(ComputerStatus::Waiting(the_code()), Arranger::ThisComputer);

        assert_eq!(
            board_state(&snapshot, None).cards[1].look,
            CardLook::Waiting(the_code())
        );
        assert_eq!(
            pairing_hint_state(&snapshot),
            Some(PairingHintState::Code {
                name: "air-13".into(),
                code: the_code(),
            })
        );
        assert_eq!(pairing_hint_state(&snapshot_with(Vec::new())), None);
    }

    #[test]
    fn an_ask_to_pair_says_how_many_tries_are_left_after_a_wrong_code() {
        let mut snapshot = snapshot_with(Vec::new());
        let ask = |wrong| PairingAsk {
            computer: computer("air", "air-13"),
            wrong,
            namesake: None,
        };
        let said = |snapshot: &Snapshot| {
            pairing_ask_state(snapshot)
                .expect("the ask is shown")
                .wrong
                .map(|line| line.to_string())
        };

        assert_eq!(pairing_ask_state(&snapshot), None);
        snapshot.pairing = Some(ask(0));
        assert_eq!(
            pairing_ask_state(&snapshot),
            Some(PairingAskState {
                computer: id("air"),
                name: "air-13".into(),
                namesake: None,
                wrong: None,
            })
        );
        snapshot.pairing = Some(ask(1));
        assert_eq!(
            said(&snapshot).as_deref(),
            Some("Wrong code. 2 tries left.")
        );
        snapshot.pairing = Some(ask(2));
        assert_eq!(said(&snapshot).as_deref(), Some("Wrong code. 1 try left."));
    }

    #[test]
    fn a_declined_toast_names_the_computer() {
        let mut snapshot = snapshot_with(Vec::new());
        snapshot.toast = Some(WindowToast {
            number: 4,
            toast: Toast::Declined(computer("air", "air-13")),
        });

        assert_eq!(
            toast_state(&snapshot),
            Some(ToastState {
                number: 4,
                news: ToastNews::Declined {
                    name: "air-13".into()
                },
            })
        );
        assert_eq!(toast_state(&snapshot_with(Vec::new())), None);
    }

    #[test]
    fn the_board_has_no_joins_while_this_computer_is_alone() {
        let board = board_state(&snapshot_with(Vec::new()), None);

        assert_eq!(board.joins, Vec::new());
    }

    #[test]
    fn a_join_is_drawn_live_or_down_with_no_round_trip_yet() {
        let mut snapshot = snapshot_with(Vec::new());
        let join_of = |toward| {
            let mut desk = Desk::new(computer("this", "this-mac"));
            let cell = match toward {
                Toward::Right => Cell::new(3, 1),
                Toward::Down => Cell::new(2, 2),
            };
            desk.place(computer("air", "air-13"), cell.expect("on the board"));
            desk.joins()[0]
        };
        snapshot.joins = vec![
            DeskJoin {
                join: join_of(Toward::Right),
                live: true,
                round_trip: None,
            },
            DeskJoin {
                join: join_of(Toward::Down),
                live: false,
                round_trip: None,
            },
        ];

        let board = board_state(&snapshot, None);

        assert_eq!(
            board.joins,
            vec![
                JoinState {
                    from: Cell::MIDDLE,
                    toward: Toward::Right,
                    look: JoinLook::Live { latency_ms: None },
                },
                JoinState {
                    from: Cell::MIDDLE,
                    toward: Toward::Down,
                    look: JoinLook::Down,
                },
            ]
        );
    }

    #[test]
    fn a_live_join_shows_its_round_trip_in_whole_milliseconds() {
        let mut desk = Desk::new(computer("this", "this-mac"));
        desk.place(
            computer("air", "air-13"),
            Cell::new(3, 1).expect("on the board"),
        );
        let join = desk.joins()[0];
        let mut snapshot = snapshot_with(Vec::new());

        snapshot.joins = vec![DeskJoin {
            join,
            live: true,
            round_trip: Some(Duration::from_micros(2400)),
        }];
        let live = board_state(&snapshot, None).joins[0].look;
        snapshot.joins = vec![DeskJoin {
            join,
            live: false,
            round_trip: None,
        }];
        let down = board_state(&snapshot, None).joins[0].look;

        assert_eq!(
            live,
            JoinLook::Live {
                latency_ms: Some(2)
            }
        );
        assert_eq!(down, JoinLook::Down);
    }

    #[test]
    fn a_computer_on_the_desk_that_is_not_this_one_is_offline_and_not_chosen() {
        let mut snapshot = snapshot_with(Vec::new());
        snapshot.desk.push(OnDesk {
            computer: computer("air", "air-13"),
            cell: Cell::new(3, 1).expect("on the board"),
            status: ComputerStatus::Offline,
            round_trips: Vec::new(),
            disagreement: None,
            arranger: Arranger::ThisComputer,
            ssh_host: None,
            namesake: None,
        });

        let board = board_state(&snapshot, None);

        let air = &board.cards[1];
        assert_eq!(air.look, CardLook::Offline);
        assert!(!air.selected);
        assert_eq!(air.cell, Cell::new(3, 1).expect("on the board"));
    }

    #[test]
    fn a_connected_computer_on_the_desk_looks_connected() {
        let mut snapshot = snapshot_with(Vec::new());
        snapshot.desk.push(OnDesk {
            computer: computer("air", "air-13"),
            cell: Cell::new(3, 1).expect("on the board"),
            status: ComputerStatus::Connected,
            round_trips: Vec::new(),
            disagreement: None,
            arranger: Arranger::ThisComputer,
            ssh_host: None,
            namesake: None,
        });

        let board = board_state(&snapshot, None);

        assert_eq!(board.cards[1].look, CardLook::Connected);
        assert!(!board.cards[1].selected);
    }

    #[test]
    fn a_placed_computer_looks_placed_on_the_shelf() {
        let snapshot = snapshot_with(vec![placed("air", "air-13")]);

        let looks: Vec<_> = shelf_state(&snapshot)
            .cards
            .iter()
            .map(|card| card.look)
            .collect();

        assert_eq!(looks, [ShelfCardLook::Placed]);
    }

    #[test]
    fn the_inspector_shows_this_computer_with_no_address_and_no_secured_link() {
        let inspector = inspector_state(&snapshot_with(Vec::new()), None);

        assert_eq!(
            inspector,
            InspectorState {
                name: "this-mac".into(),
                os: Os::Mac,
                address: None,
                encryption: None,
                note: None,
                lock_screen: None,
                removable: false,
                key: key_lines(&computer("this", "this-mac").id),
                ssh: None,
            }
        );
    }

    #[test]
    fn the_inspector_says_of_this_computer_alone_who_can_use_its_lock_screen() {
        let mut snapshot = butterbook();
        let other = snapshot.desk[2].computer.id.clone();
        let lock_screen = |snapshot: &Snapshot, chosen: Option<&ComputerId>| {
            inspector_state(snapshot, chosen)
                .lock_screen
                .map(|said| said.short.to_string())
        };
        assert_eq!(lock_screen(&snapshot, None), None);

        for (choice, short) in [
            (SecureDesktop::Open, "Lock screen open to others"),
            (SecureDesktop::Shut, "Lock screen shut to others"),
        ] {
            snapshot.secure_desktop = Some(choice);
            assert_eq!(lock_screen(&snapshot, None).as_deref(), Some(short));
            assert_eq!(lock_screen(&snapshot, Some(&other)), None);
        }
    }

    #[test]
    fn a_key_shows_as_four_lines_of_four_groups_of_four_digits() {
        let id = ComputerId::from_fingerprint(fingerprint(0xab));

        assert_eq!(
            key_lines(&id),
            ["abab abab abab abab"; 4].map(SharedString::from),
            "the same digits the other computer shows for its own key"
        );
    }

    #[test]
    fn a_notice_in_the_snapshot_becomes_its_card() {
        let mut snapshot = snapshot_with(Vec::new());
        snapshot.notice = Some(WindowNotice {
            number: 3,
            notice: Notice::of(NoticeKind::FoundNearby, computer("air", "air-13")),
        });

        assert_eq!(
            notice_state(&snapshot),
            Some(NoticeState {
                number: 3,
                who: "air-13".into(),
                several: false,
                kind: NoticeKind::FoundNearby,
            })
        );
    }

    #[test]
    fn no_notice_no_card() {
        assert_eq!(notice_state(&snapshot_with(Vec::new())), None);
    }

    #[test]
    fn an_empty_shelf_shows_no_card() {
        assert_eq!(
            shelf_state(&snapshot_with(Vec::new())),
            ShelfState::default()
        );
    }

    fn cell(column: u8, row: u8) -> Cell {
        Cell::new(column, row).expect("on the board")
    }

    fn on_desk(computer: Computer, at: Cell, status: ComputerStatus, arranger: Arranger) -> OnDesk {
        OnDesk {
            computer,
            cell: at,
            status,
            round_trips: Vec::new(),
            disagreement: None,
            arranger,
            ssh_host: None,
            namesake: None,
        }
    }

    /// butterbook's desk of burrow#66: macpro-xiyo's new key, connected, stands above its old key, which holds the cell
    /// where macpro-xiyo puts butterbook.
    fn butterbook() -> Snapshot {
        let mut snapshot = snapshot_with(Vec::new());
        snapshot.this_computer = computer("butterbook", "butterbook");
        snapshot.desk[0].computer = snapshot.this_computer.clone();
        let old = computer("old-macpro", "macpro-xiyo");
        snapshot.desk.push(on_desk(
            old.clone(),
            cell(1, 1),
            ComputerStatus::Offline,
            Arranger::Other,
        ));
        let mut macpro = on_desk(
            computer_with_fingerprint(5, "macpro-xiyo"),
            cell(1, 0),
            ComputerStatus::Connected,
            Arranger::Other,
        );
        macpro.disagreement = Some(Disagreement::Here { by: old });
        snapshot.desk.push(macpro);
        snapshot.connections = vec![Connection {
            remote_desktop: burrow_app::RemoteDesktopThere::NotSaid,
            remote_desktop_certificate: burrow_app::CertificateThere::NotAsked,
            input: burrow_app::InputStatus::Allowed,
            peer: Peer {
                fingerprint: fingerprint(5),
                key_exchange: KeyExchange::PostQuantum,
                code: pairing_code(482_913),
            },
            address: "192.168.0.33:7700".parse().expect("an address"),
        }];
        snapshot
    }

    #[test]
    fn another_computer_that_cannot_be_controlled_is_said_without_selecting_its_card() {
        use burrow_domain::InputStatus;
        let mut snapshot = butterbook();
        assert_eq!(access_state(&snapshot), []);
        snapshot.input = InputStatus::MissingBoth;
        assert_eq!(access_state(&snapshot), [], "this computer has its own row");
        snapshot.connections[0].input = InputStatus::MissingInputMonitoring;
        assert_eq!(
            access_state(&snapshot),
            [AccessState {
                computer: "macpro-xiyo".into(),
                status: InputStatus::MissingInputMonitoring
            }]
        );
    }

    #[test]
    fn this_computers_permissions_are_shown_in_every_state_and_unknown_while_stopped() {
        use burrow_domain::InputStatus;
        let mut snapshot = butterbook();
        for status in [
            InputStatus::Checking,
            InputStatus::Allowed,
            InputStatus::MissingAccessibility,
            InputStatus::MissingInputMonitoring,
            InputStatus::MissingBoth,
            InputStatus::Unavailable,
        ] {
            snapshot.input = status;
            assert_eq!(
                permissions_state(&snapshot),
                PermissionsState {
                    input: Some(status)
                }
            );
        }
        snapshot.sharing = Sharing::Stopped;
        snapshot.input = InputStatus::Checking;
        assert_eq!(
            permissions_state(&snapshot),
            PermissionsState { input: None }
        );
    }

    #[test]
    fn a_disagreement_here_is_marked_on_the_card_and_said_under_the_board() {
        let snapshot = butterbook();

        let cards = board_state(&snapshot, None).cards;

        assert_eq!(
            cards
                .iter()
                .map(|card| card.disagrees.as_deref())
                .collect::<Vec<_>>(),
            [
                None,
                None,
                Some("Desks disagree: macpro-xiyo belongs where another macpro-xiyo stands"),
            ]
        );
        assert_eq!(
            pairing_hint_state(&snapshot),
            Some(PairingHintState::Disagreeing {
                said: "Desks disagree: macpro-xiyo belongs where another macpro-xiyo stands. Move or remove the \
                       other macpro-xiyo, or move the two on macpro-xiyo."
                    .into(),
            })
        );
    }

    #[test]
    fn a_disagreement_there_names_the_computer_in_the_way_there() {
        let mut snapshot = snapshot_with(Vec::new());
        snapshot.this_computer = computer("macpro", "macpro-xiyo");
        let mut butterbook = on_desk(
            computer("butterbook", "butterbook"),
            cell(3, 1),
            ComputerStatus::Connected,
            Arranger::ThisComputer,
        );
        butterbook.disagreement = Some(Disagreement::There {
            by: ComputerName::from_claim("macpro-xiyo").expect("a name"),
        });
        snapshot.desk.push(butterbook);

        assert_eq!(
            pairing_hint_state(&snapshot),
            Some(PairingHintState::Disagreeing {
                said: "Desks disagree: on butterbook, another macpro-xiyo stands where this computer belongs. \
                       Move or remove the other macpro-xiyo there, or move butterbook here."
                    .into(),
            })
        );
        snapshot.desk[1].disagreement = Some(Disagreement::There {
            by: ComputerName::from_claim("air").expect("a name"),
        });
        assert_eq!(
            board_state(&snapshot, None).cards[1].disagrees.as_deref(),
            Some("Desks disagree: on butterbook, air stands where this computer belongs")
        );
    }

    #[test]
    fn a_code_to_type_comes_before_a_disagreement() {
        let mut snapshot = butterbook();
        snapshot.desk.push(on_desk(
            computer("air", "air-13"),
            cell(3, 1),
            ComputerStatus::Waiting(the_code()),
            Arranger::ThisComputer,
        ));

        assert_eq!(
            pairing_hint_state(&snapshot),
            Some(PairingHintState::Code {
                name: "air-13".into(),
                code: the_code(),
            })
        );
    }

    #[test]
    fn the_chosen_computer_is_bracketed_and_described() {
        let snapshot = butterbook();
        let macpro = snapshot.desk[2].computer.id.clone();

        let board = board_state(&snapshot, Some(&macpro));
        let inspector = inspector_state(&snapshot, Some(&macpro));

        assert_eq!(
            board
                .cards
                .iter()
                .map(|card| card.selected)
                .collect::<Vec<_>>(),
            [false, false, true]
        );
        assert_eq!(
            inspector,
            InspectorState {
                name: "macpro-xiyo".into(),
                os: Os::Mac,
                address: Some("192.168.0.33".into()),
                encryption: Some("TLS 1.3 \u{b7} ML-KEM".into()),
                note: Some("Arranged on macpro-xiyo".into()),
                lock_screen: None,
                removable: true,
                key: inspector.key.clone(),
                ssh: None,
            }
        );
    }

    /// `butterbook`, with macpro-xiyo a Windows computer that said `there` of Remote Desktop.
    fn beside_windows(there: RemoteDesktopThere) -> (Snapshot, ComputerId) {
        let mut snapshot = butterbook();
        snapshot.desk[2].computer.os = Os::Windows;
        snapshot.connections[0].remote_desktop = there;
        let id = snapshot.desk[2].computer.id.clone();
        (snapshot, id)
    }

    #[test]
    fn a_windows_computer_says_whether_remote_desktop_is_on_and_offers_what_can_be_done() {
        use RemoteDesktopStatus::{HeldOff, NoHost, Off, On, Unreadable};
        use RemoteDesktopThere::{Said, TurningOn};
        let said = |there| {
            let (snapshot, id) = beside_windows(there);
            remote_desktop_state(&snapshot, Some(&id)).map(|state| {
                (
                    state.heading.to_string(),
                    state.help.to_string(),
                    state.switch,
                )
            })
        };
        let words =
            |heading: &str, help: &str, switch| Some((heading.to_owned(), help.to_owned(), switch));

        assert_eq!(
            said(Said(On)),
            words(
                "Remote Desktop is on",
                "macpro-xiyo takes Remote Desktop connections. Sign in with an account of macpro-xiyo that has a password.",
                Some(RemoteDesktopSwitch::Open)
            )
        );
        assert_eq!(
            said(Said(Off)),
            words(
                "Remote Desktop is off",
                "macpro-xiyo takes no Remote Desktop connections.",
                Some(RemoteDesktopSwitch::TurnOn)
            )
        );
        assert_eq!(
            said(TurningOn),
            words(
                "Remote Desktop is off",
                "macpro-xiyo is turning it on.",
                Some(RemoteDesktopSwitch::TurningOn)
            )
        );
        assert_eq!(
            said(Said(HeldOff)),
            words(
                "Remote Desktop is off",
                "An administrator\u{2019}s policy on macpro-xiyo holds it off, so Burrow can\u{2019}t turn it on.",
                None
            )
        );
        assert_eq!(
            said(Said(NoHost)),
            words(
                "No Remote Desktop",
                "macpro-xiyo has Windows Home, which takes no Remote Desktop connections.",
                None
            )
        );
        assert_eq!(
            said(Said(Unreadable)),
            words(
                "Remote Desktop",
                "Burrow on macpro-xiyo could not read whether it is on.",
                None
            )
        );
        assert_eq!(said(RemoteDesktopThere::NotSaid), None);
    }

    #[test]
    fn what_can_be_opened_or_turned_on_is_offered_whichever_card_is_chosen() {
        use RemoteDesktopStatus::{HeldOff, NoHost, Off, On, Unreadable};
        use RemoteDesktopThere::{NotSaid, Said, TurningOn};
        let offered = |there| {
            let (snapshot, _) = beside_windows(there);
            let offers = remote_desktop_offers(&snapshot, None).into_iter();
            offers
                .map(|offer| (offer.name.to_string(), offer.switch))
                .collect::<Vec<_>>()
        };
        for (there, switch) in [
            (Said(On), RemoteDesktopSwitch::Open),
            (Said(Off), RemoteDesktopSwitch::TurnOn),
            (TurningOn, RemoteDesktopSwitch::TurningOn),
        ] {
            assert_eq!(offered(there), [("macpro-xiyo".to_owned(), switch)]);
        }
        for there in [NotSaid, Said(HeldOff), Said(NoHost), Said(Unreadable)] {
            assert_eq!(offered(there), [], "{there:?}");
        }

        let (mut snapshot, id) = beside_windows(Said(On));
        assert_eq!(
            remote_desktop_offers(&snapshot, Some(&id)),
            [],
            "of the one chosen more is said"
        );
        snapshot.desk[2].status = ComputerStatus::Offline;
        assert_eq!(remote_desktop_offers(&snapshot, None), []);
    }

    #[test]
    fn remote_desktop_is_not_known_of_a_windows_computer_not_connected() {
        let (mut snapshot, id) = beside_windows(RemoteDesktopThere::NotSaid);
        snapshot.desk[2].status = ComputerStatus::Offline;
        snapshot.connections.clear();

        assert_eq!(
            remote_desktop_state(&snapshot, Some(&id)).map(|state| (state.help, state.switch)),
            Some((
                "Whether it is on shows once macpro-xiyo is connected.".into(),
                None
            ))
        );
        assert_eq!(remote_desktop_ask(&snapshot, &id), None);
    }

    #[test]
    fn remote_desktop_is_said_only_of_another_computer_with_windows() {
        let off = RemoteDesktopThere::Said(RemoteDesktopStatus::Off);
        let (mut snapshot, id) = beside_windows(off);
        assert_eq!(remote_desktop_state(&snapshot, None), None, "this computer");

        snapshot.desk[2].computer.os = Os::Mac;
        assert_eq!(remote_desktop_state(&snapshot, Some(&id)), None, "a Mac");
    }

    #[test]
    fn turning_on_remote_desktop_asks_only_while_it_is_off() {
        let asked = |there| {
            let (snapshot, id) = beside_windows(there);
            remote_desktop_ask(&snapshot, &id).map(|ask| (ask.title, ask.detail, ask.yes))
        };

        assert_eq!(
            asked(RemoteDesktopThere::Said(RemoteDesktopStatus::Off)),
            Some((
                "Turn on Remote Desktop to macpro-xiyo?".into(),
                "Any device on its network can then try to sign in to macpro-xiyo, with an account of macpro-xiyo \
                 that has a password. Turn it off again in Windows Settings there."
                    .into(),
                "Turn on".into(),
            ))
        );
        for there in [
            RemoteDesktopThere::NotSaid,
            RemoteDesktopThere::TurningOn,
            RemoteDesktopThere::Said(RemoteDesktopStatus::On),
            RemoteDesktopThere::Said(RemoteDesktopStatus::HeldOff),
        ] {
            assert_eq!(asked(there), None, "{there:?}");
        }
    }

    /// `butterbook`, with a Windows computer of another place that is reached so. While it is linked over Tailscale it said
    /// that Remote Desktop to it is on.
    fn with_far(reach: Reach) -> (Snapshot, ComputerId) {
        let mut snapshot = butterbook();
        let far = Computer {
            os: Os::Windows,
            ..computer_with_fingerprint(9, "office-pc")
        };
        let id = far.id.clone();
        if matches!(reach, Reach::Tailscale { .. }) {
            snapshot.connections.push(Connection {
                peer: Peer {
                    fingerprint: fingerprint(9),
                    ..snapshot.connections[0].peer
                },
                address: "100.64.0.9:24800".parse().expect("an address"),
                input: InputStatus::Checking,
                remote_desktop: RemoteDesktopThere::Said(RemoteDesktopStatus::On),
                remote_desktop_certificate: CertificateThere::NotAsked,
            });
        }
        snapshot.elsewhere = vec![Far {
            computer: far,
            place: None,
            reach,
        }];
        (snapshot, id)
    }

    const LINKED: Reach = Reach::Tailscale {
        round_trip: Some(Duration::from_micros(18_400)),
    };

    #[test]
    fn a_computer_elsewhere_says_how_it_is_reached_or_why_it_is_not() {
        let said = |reach| {
            let (snapshot, _) = with_far(reach);
            let states = elsewhere_state(&snapshot, None);
            let Some(ElsewhereState::Computers { groups, .. }) = states.as_ref() else {
                panic!("it is listed: {states:?}");
            };
            let far = &groups[0].computers[0];
            (far.is_reached, far.reach.to_string())
        };

        assert_eq!(said(LINKED), (true, "Tailscale \u{b7} 18 ms".to_owned()));
        assert_eq!(
            said(Reach::Tailscale { round_trip: None }),
            (true, "Tailscale".to_owned())
        );
        assert_eq!(
            said(Reach::Nearby),
            (true, "Nearby, on the shelf".to_owned())
        );
        assert_eq!(said(Reach::Silent), (false, "Not answering".to_owned()));
        for reach in [Reach::OutOfReach, Reach::NoWay] {
            assert_eq!(said(reach), (false, "Not reachable".to_owned()));
        }
    }

    #[test]
    fn tailscale_is_shown_before_there_is_anybody_elsewhere() {
        let mut snapshot = butterbook();
        snapshot.tailscale = Some(tailscale_on(1));
        let Some(ElsewhereState::Computers { groups, tailscale }) =
            elsewhere_state(&snapshot, None)
        else {
            panic!("the panel stays at a place");
        };
        assert_eq!(groups, []);
        assert!(tailscale.expect("the system says").is_on);
    }

    #[test]
    fn outside_only_linked_computers_have_a_screen_to_open() {
        let (mut snapshot, id) = with_far(LINKED);
        snapshot.whereabouts = Whereabouts::Outside {
            network: Some(burrow_testkit::build::network(9)),
        };
        snapshot.tailscale = Some(tailscale_on(1));
        snapshot.elsewhere.push(Far {
            computer: computer_with_fingerprint(8, "mini"),
            place: None,
            reach: Reach::Silent,
        });
        let state = outside_state(&snapshot, Some(&id)).expect("no place");
        assert_eq!(state.linked.len(), 1);
        assert!(state.linked[0].selected);
        assert_eq!(state.linked[0].switch, Some(RemoteDesktopSwitch::Open));
        assert_eq!(state.silent.len(), 1);
        assert_eq!(state.silent[0].reach.as_str(), "Not answering");
        assert_eq!(state.silent[0].switch, None);
        assert!(matches!(
            elsewhere_state(&snapshot, Some(&id)),
            Some(ElsewhereState::Outside {
                can_ask: true,
                tailscale: Some(TailscaleState { is_on: true, .. }),
                ..
            })
        ));
        assert_eq!(remote_desktop_offers(&snapshot, None), []);
        snapshot.whereabouts = Whereabouts::Between {
            last: burrow_testkit::build::at_home().place(),
        };
        assert_eq!(outside_state(&snapshot, None), None);
    }

    #[test]
    fn outside_an_empty_board_explains_why_nobody_answers() {
        let (mut snapshot, _) = with_far(Reach::OutOfReach);
        snapshot.whereabouts = Whereabouts::Outside { network: None };
        snapshot.sharing = Sharing::On;
        for (tailscale, why) in [
            (Tailscale::Off, "Tailscale is off on this computer."),
            (
                Tailscale::NotInstalled,
                "Tailscale is not installed on this computer.",
            ),
            (tailscale_on(1), "None of them answers."),
        ] {
            snapshot.tailscale = Some(tailscale);
            let state = outside_state(&snapshot, None).expect("outside");
            assert_eq!(state.linked, []);
            assert_eq!(state.why.as_str(), why);
        }
        snapshot.sharing = Sharing::Stopped;
        assert_eq!(
            outside_state(&snapshot, None)
                .expect("outside")
                .why
                .as_str(),
            "Sharing is stopped on this computer."
        );
        snapshot.whereabouts = Whereabouts::Between { last: None };
        assert_eq!(
            outside_state(&snapshot, None)
                .expect("between")
                .why
                .as_str(),
            "The network changed."
        );
        assert!(matches!(
            elsewhere_state(&snapshot, None),
            Some(ElsewhereState::Outside { can_ask: false, .. })
        ));
    }

    #[test]
    fn the_list_says_why_other_places_cannot_be_reached() {
        let said = |tailscale, reach, whereabouts| {
            let (mut snapshot, _) = with_far(reach);
            snapshot.tailscale = tailscale;
            snapshot.whereabouts = whereabouts;
            tailscale_state(&snapshot).map(|state| (state.status, state.note.to_string()))
        };
        let home = burrow_testkit::build::at_home();
        let outside = Whereabouts::Outside { network: None };
        let between = Whereabouts::Between { last: home.place() };
        let words = |status: &'static str, note: &str| Some((status.into(), note.to_owned()));

        assert_eq!(
            said(Some(tailscale_on(1)), LINKED, home),
            words("On", "The way to computers at other places.")
        );
        assert_eq!(
            said(Some(tailscale_on(1)), Reach::OutOfReach, between),
            words("On", "The way to computers at other places."),
            "for the moment that the network changes"
        );
        assert_eq!(
            said(Some(tailscale_on(1)), Reach::NoWay, home),
            words(
                "On",
                "Not found yet: office-pc. Have it at one place with this computer once, with Tailscale on both."
            )
        );
        assert_eq!(
            said(Some(Tailscale::Off), Reach::OutOfReach, home),
            words(
                "Off",
                "Until it is on, other places can\u{2019}t be reached. Sharing here goes on."
            )
        );
        assert_eq!(
            said(Some(Tailscale::NotInstalled), Reach::OutOfReach, outside),
            words(
                "Not installed",
                "Without it, other places can\u{2019}t be reached."
            )
        );
        assert_eq!(said(None, Reach::OutOfReach, home), None);
    }

    #[test]
    fn while_sharing_is_stopped_that_is_why_other_places_cannot_be_reached() {
        let said = |tailscale| {
            let (mut snapshot, _) = with_far(Reach::OutOfReach);
            snapshot.sharing = Sharing::Stopped;
            snapshot.tailscale = Some(tailscale);
            let state = tailscale_state(&snapshot).expect("it is told");
            state.note.to_string()
        };

        assert_eq!(
            said(tailscale_on(1)),
            "While sharing is stopped, other places can\u{2019}t be reached."
        );
        assert_eq!(
            said(Tailscale::Off),
            "Until it is on, other places can\u{2019}t be reached."
        );
    }

    #[test]
    fn remote_desktop_opens_to_a_computer_linked_from_elsewhere() {
        let (snapshot, id) = with_far(LINKED);

        let state = remote_desktop_state(&snapshot, Some(&id)).expect("it is described");
        assert_eq!(state.switch, Some(RemoteDesktopSwitch::Open));
        assert_eq!(remote_desktop_offers(&snapshot, None), []);
        let Some(ElsewhereState::Computers { groups, .. }) = elsewhere_state(&snapshot, None)
        else {
            panic!("it has a row")
        };
        assert_eq!(
            groups[0].computers[0].switch,
            Some(RemoteDesktopSwitch::Open)
        );
        let opened = open_remote_desktop(&snapshot, &id).expect("it opens");
        assert_eq!(opened.computer.id, id);
        assert_eq!(opened.there, There::of(&snapshot, &id));

        for reach in [Reach::Silent, Reach::OutOfReach, Reach::NoWay] {
            let (snapshot, id) = with_far(reach);
            let state = remote_desktop_state(&snapshot, Some(&id)).expect("it is described");
            assert_eq!(state.switch, None, "{reach:?}");
            assert_eq!(remote_desktop_offers(&snapshot, None), []);
            assert_eq!(open_remote_desktop(&snapshot, &id), None);
        }
    }

    #[test]
    fn a_linked_computer_is_described_with_the_address_and_the_secured_link() {
        let (snapshot, id) = with_far(LINKED);
        let inspector = inspector_state(&snapshot, Some(&id));
        assert_eq!(inspector.address, Some("100.64.0.9".into()));
        assert_eq!(inspector.encryption, Some("TLS 1.3 \u{b7} ML-KEM".into()));

        let (snapshot, id) = with_far(Reach::Silent);
        let inspector = inspector_state(&snapshot, Some(&id));
        assert_eq!((inspector.address, inspector.encryption), (None, None));
    }

    /// A laptop of this desk that somebody took along: its card stays what it is, and Remote Desktop goes to where it is.
    #[test]
    fn a_computer_of_this_desk_that_was_taken_along_stays_its_card() {
        let (mut snapshot, id) = with_far(LINKED);
        snapshot.desk.push(on_desk(
            snapshot.elsewhere[0].computer.clone(),
            cell(2, 0),
            ComputerStatus::Offline,
            Arranger::ThisComputer,
        ));

        let board = board_state(&snapshot, Some(&id));
        let selected = board.cards.iter().filter(|card| card.selected);
        assert_eq!(selected.map(|card| &card.id).collect::<Vec<_>>(), [&id]);
        let asked = remove_ask(&snapshot, &id).expect("it can be taken off");
        assert!(!asked.everywhere, "off this desk, as any card");
        assert_eq!(
            remote_desktop_offers(&snapshot, None).len(),
            0,
            "only its row in Elsewhere offers it"
        );
        assert!(open_remote_desktop(&snapshot, &id).is_some());
    }

    #[test]
    fn a_computer_not_heard_has_no_address_and_can_be_removed() {
        let snapshot = butterbook();

        let inspector = inspector_state(&snapshot, Some(&id("old-macpro")));

        assert_eq!(inspector.address, None);
        assert_eq!(inspector.encryption, None);
        assert!(inspector.removable);
    }

    #[test]
    fn a_chosen_computer_that_left_the_desk_hands_the_choice_back_to_this_computer() {
        let snapshot = butterbook();

        let board = board_state(&snapshot, Some(&id("gone")));

        assert_eq!(
            board
                .cards
                .iter()
                .map(|card| card.selected)
                .collect::<Vec<_>>(),
            [true, false, false]
        );
        assert_eq!(
            inspector_state(&snapshot, Some(&id("gone"))).name.as_ref(),
            "butterbook"
        );
    }

    #[test]
    fn an_ask_to_pair_names_the_computer_of_the_same_name_on_the_desk() {
        let mut snapshot = butterbook();
        snapshot.pairing = Some(PairingAsk {
            computer: computer_with_fingerprint(6, "macpro-xiyo"),
            wrong: 0,
            namesake: Some(computer("old-macpro", "macpro-xiyo")),
        });

        assert_eq!(
            pairing_ask_state(&snapshot).and_then(|ask| ask.namesake),
            Some(Namesake {
                computer: id("old-macpro"),
                name: "macpro-xiyo".into(),
            })
        );
    }

    #[test]
    fn remove_asks_what_taking_the_computer_off_does() {
        let mut snapshot = butterbook();
        snapshot.shelf = vec![placed("air", "air-13")];
        snapshot.desk.push(on_desk(
            computer("air", "air-13"),
            cell(3, 1),
            ComputerStatus::Offline,
            Arranger::ThisComputer,
        ));
        let asked = |computer: &str| {
            remove_ask(&snapshot, &id(computer)).map(|ask| {
                (
                    ask.title.to_string(),
                    ask.detail.to_string(),
                    ask.yes.to_string(),
                )
            })
        };
        let macpro = snapshot.desk[2].computer.id.clone();

        assert_eq!(
            remove_ask(&snapshot, &macpro).map(|ask| (ask.title, ask.detail, ask.yes)),
            Some((
                "End pairing with macpro-xiyo?".into(),
                "It comes off the desk here and on macpro-xiyo. Pairing again starts with a new code.".into(),
                "End pairing".into(),
            ))
        );
        assert_eq!(
            asked("old-macpro"),
            Some((
                "End pairing with macpro-xiyo?".to_owned(),
                "It is not heard nearby, so it leaves the desk and is trusted no more.".to_owned(),
                "End pairing".to_owned(),
            ))
        );
        assert_eq!(
            asked("air"),
            Some((
                "Remove air-13?".to_owned(),
                "It goes back to the shelf, where it can be placed again.".to_owned(),
                "Remove".to_owned(),
            ))
        );
        assert_eq!(asked("butterbook"), None, "this computer stays on its desk");
        assert_eq!(asked("gone"), None);
    }
}
