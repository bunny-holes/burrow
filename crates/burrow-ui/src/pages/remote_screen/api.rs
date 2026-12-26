//! What the window says of the other computer's screen, from the snapshot of its own core.

use burrow_app::port::remote_screen::End;
use burrow_app::remote_screen::{Snapshot, Stage, Trouble};
use saseon::SharedString;

use super::ui::{SignInState, StripState};
use crate::shared::text::whole_milliseconds;

pub(super) fn strip_state(snapshot: &Snapshot) -> StripState {
    let way = match snapshot.round_trip {
        _ if !snapshot.is_reachable => "Not reachable".to_owned(),
        Some(round_trip) => format!("Nearby · {} ms", whole_milliseconds(round_trip)),
        None => "Nearby".to_owned(),
    };
    StripState {
        name: name(snapshot),
        os: snapshot.computer.os,
        way: way.into(),
        is_reachable: snapshot.is_reachable,
        is_shown: matches!(snapshot.stage, Stage::Shown { .. }),
    }
}

/// What the window asks for before there is a screen; none once there is one.
pub(super) fn sign_in_state(snapshot: &Snapshot) -> Option<SignInState> {
    let (trouble, is_signing_in) = match &snapshot.stage {
        Stage::SignIn { trouble } => (trouble.as_ref(), false),
        Stage::SigningIn => (None, true),
        Stage::Shown { .. } => return None,
    };
    let name = name(snapshot);
    Some(SignInState {
        heading: format!("Sign in to {name}").into(),
        note: format!(
            "With an account of {name} that has a password. The password goes to {name} alone and is not kept."
        )
        .into(),
        trouble: trouble.map(|trouble| said_of(trouble, &name)),
        is_signing_in,
    })
}

pub(super) fn name(snapshot: &Snapshot) -> SharedString {
    snapshot.computer.name.to_string().into()
}

/// Why there is no screen, and what the user can do about it.
fn said_of(trouble: &Trouble, name: &str) -> SharedString {
    match trouble {
        Trouble::NotConnected => {
            format!("{name} is not connected now, or its Remote Desktop is off. Try again once it is back.")
        }
        Trouble::NoCertificate => format!(
            "Burrow on {name} did not say how to know its Remote Desktop, so nobody was signed in. Try again."
        ),
        Trouble::Ended(end) => match end {
            End::Closed => "The screen was closed.".to_owned(),
            End::NoAnswer => format!("Remote Desktop on {name} does not answer."),
            End::AnotherComputer => format!(
                "What answers there could not prove that it is {name}, so it was told neither your name nor your \
                 password. Try again: {name} may have a new certificate."
            ),
            End::WrongSignIn => "The user name or the password is wrong.".to_owned(),
            End::NotAllowed => format!(
                "{name} does not let this account in over Remote Desktop. It may have no password, be locked, or not be \
                 one of its Remote Desktop users."
            ),
            End::EndedThere => format!("The session on {name} was ended there."),
            End::Failed(why) => format!("The screen of {name} was lost: {why}."),
        },
    }
    .into()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use burrow_app::port::remote_screen::{Picture, Pointer};
    use burrow_domain::{Computer, Os};
    use burrow_testkit::build::computer;

    use super::*;

    fn snapshot(stage: Stage) -> Snapshot {
        Snapshot {
            computer: Computer {
                os: Os::Windows,
                ..computer("tei", "able-tei")
            },
            is_reachable: true,
            round_trip: None,
            stage,
            typing: false,
        }
    }

    fn asked(trouble: Option<Trouble>) -> SignInState {
        sign_in_state(&snapshot(Stage::SignIn { trouble })).expect("it asks who signs in")
    }

    #[test]
    fn the_strip_says_how_far_the_other_computer_is() {
        let mut snapshot = snapshot(Stage::SigningIn);
        assert_eq!(strip_state(&snapshot).way, "Nearby");
        snapshot.round_trip = Some(Duration::from_micros(2_600));
        assert_eq!(strip_state(&snapshot).way, "Nearby · 3 ms");
        snapshot.is_reachable = false;
        assert_eq!(strip_state(&snapshot).way, "Not reachable");
    }

    #[test]
    fn nothing_is_asked_once_the_screen_is_shown() {
        let shown = Stage::Shown {
            picture: Picture {
                width: 1,
                height: 1,
                tiles: [].into(),
            },
            pointer: Pointer::Arrow,
        };
        assert_eq!(sign_in_state(&snapshot(shown.clone())), None);
        assert!(strip_state(&snapshot(shown)).is_shown);
        assert!(!strip_state(&snapshot(Stage::SigningIn)).is_shown);
    }

    #[test]
    fn it_asks_who_signs_in_and_says_where_the_password_goes() {
        let first = asked(None);
        assert_eq!(first.heading, "Sign in to able-tei");
        assert!(first.note.contains("goes to able-tei alone"));
        assert_eq!((first.trouble, first.is_signing_in), (None, false));

        let while_it_signs_in = sign_in_state(&snapshot(Stage::SigningIn)).expect("the form stays");
        assert!(while_it_signs_in.is_signing_in);
    }

    #[test]
    fn every_trouble_reads_as_sentences() {
        let ends = [
            End::Closed,
            End::NoAnswer,
            End::AnotherComputer,
            End::WrongSignIn,
            End::NotAllowed,
            End::EndedThere,
            End::Failed("the connection broke".to_owned()),
        ];
        let troubles = [Trouble::NotConnected, Trouble::NoCertificate]
            .into_iter()
            .chain(ends.map(Trouble::Ended));
        for trouble in troubles {
            let said = asked(Some(trouble)).trouble.expect("something is said");
            assert!(said.starts_with(char::is_alphabetic), "{said}");
            assert!(said.ends_with('.') && !said.ends_with(".."), "{said}");
        }
    }
}
