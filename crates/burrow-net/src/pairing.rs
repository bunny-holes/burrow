//! Checking a pairing code (`PLAN.md` §1). One computer shows six digits it made up for this connection, and the user
//! types them on the other. SPAKE2, a password-authenticated key exchange, lets each end find out whether the other
//! knows the same digits and tells it nothing else. An end that does not know them has one guess each time, made with
//! what it sends, and what crosses does not help it to guess again. Six digits are enough for that and for nothing
//! weaker: sent as they are, or as a hash, they would be known at once.
//!
//! Both ends put in the two fingerprints TLS proved. A computer in the middle has a connection to each, with a key of its
//! own, so the two put in different ones, and the check fails on both even when it passes everything on (#126).

use aws_lc_rs::hmac;
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use burrow_app::port::transport::Verdict;
use burrow_domain::{Fingerprint, PairingCode};
use spake2::{Ed25519Group, Identity, Password, Spake2};

/// What the end the code was typed on sends first.
pub(crate) const OPENING: usize = SPAKE2_MESSAGE;
/// What the end that shows the code answers.
pub(crate) const ANSWER: usize = SPAKE2_MESSAGE;
/// What an end shows for having known the code.
pub(crate) const PROOF: usize = 32;

/// Which end it is, and a point of the curve.
const SPAKE2_MESSAGE: usize = 1 + 32;

/// What the end the code was typed on proves.
const TYPED: &[u8] = b"burrow pairing: the code was typed here";
/// What the end that shows the code proves.
const SHOWN: &[u8] = b"burrow pairing: the code is shown here";

/// A code for this computer to show on a new connection.
pub(crate) fn fresh_code() -> Result<PairingCode, NoRandom> {
    let mut bytes = [0; 4];
    SystemRandom::new().fill(&mut bytes).map_err(|_| NoRandom)?;
    Ok(PairingCode::from_random(bytes))
}

/// The end the code was typed on, once it opened a check.
pub(crate) struct Opened(Spake2<Ed25519Group>);

/// Opens a check of `code`, which was typed on `this` and is shown on `other`. What to send goes with it.
pub(crate) fn open(
    code: PairingCode,
    this: Fingerprint,
    other: Fingerprint,
) -> (Opened, [u8; OPENING]) {
    let (opened, opening) = Spake2::start_a(&password(code), &identity(this), &identity(other));
    (Opened(opened), message(&opening))
}

impl Opened {
    /// The proofs of the two ends, when the one that shows the code answered with `answer`.
    pub(crate) fn proofs(self, answer: &[u8; ANSWER]) -> Result<Proofs, NoCheck> {
        Proofs::after(self.0, answer)
    }
}

/// Answers `opening` as the end that shows `code`, `this`. It was typed on `other`. What to send, and the proofs of the
/// two ends.
pub(crate) fn answer(
    code: PairingCode,
    this: Fingerprint,
    other: Fingerprint,
    opening: &[u8; OPENING],
) -> Result<([u8; ANSWER], Proofs), NoCheck> {
    let (answered, answer) = Spake2::start_b(&password(code), &identity(other), &identity(this));
    Ok((message(&answer), Proofs::after(answered, opening)?))
}

/// What each end shows for having known the code. Both work out the same two only when they put in the same code and the
/// same fingerprints; to any other end they are random bytes.
pub(crate) struct Proofs(hmac::Key);

impl Proofs {
    fn after(
        exchange: Spake2<Ed25519Group>,
        from_the_other: &[u8; SPAKE2_MESSAGE],
    ) -> Result<Self, NoCheck> {
        let key = exchange.finish(from_the_other).map_err(|_| NoCheck)?;
        Ok(Self(hmac::Key::new(hmac::HMAC_SHA256, &key)))
    }

    /// What the end the code was typed on shows.
    pub(crate) fn typed(&self) -> hmac::Tag {
        hmac::sign(&self.0, TYPED)
    }

    /// What the end that shows the code shows in turn, and only once the other's was right.
    pub(crate) fn shown(&self) -> hmac::Tag {
        hmac::sign(&self.0, SHOWN)
    }

    /// Whether the end the code was typed on knew the code.
    pub(crate) fn of_typed(&self, proof: &[u8]) -> Verdict {
        self.verdict(TYPED, proof)
    }

    /// Whether the end that shows the code knew the one that was typed.
    pub(crate) fn of_shown(&self, proof: &[u8]) -> Verdict {
        self.verdict(SHOWN, proof)
    }

    fn verdict(&self, what: &[u8], proof: &[u8]) -> Verdict {
        match hmac::verify(&self.0, what, proof) {
            Ok(()) => Verdict::Right,
            Err(_) => Verdict::Wrong,
        }
    }
}

fn password(code: PairingCode) -> Password {
    Password::new(code.digits().map(|digit| b'0' + digit))
}

fn identity(computer: Fingerprint) -> Identity {
    Identity::new(computer.as_bytes())
}

fn message(bytes: &[u8]) -> [u8; SPAKE2_MESSAGE] {
    bytes
        .try_into()
        .expect("SPAKE2 on this curve sends 33 bytes")
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("the system gave no random number")]
pub(crate) struct NoRandom;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("what it sent is no part of a check")]
pub(crate) struct NoCheck;

#[cfg(test)]
mod tests {
    use super::*;

    const DESK_PC: Fingerprint = Fingerprint::from_sha256([1; 32]);
    const STUDIO: Fingerprint = Fingerprint::from_sha256([2; 32]);
    const IN_THE_MIDDLE: Fingerprint = Fingerprint::from_sha256([3; 32]);

    fn code(number: u32) -> PairingCode {
        PairingCode::from_random(number.to_be_bytes())
    }

    /// The verdicts of both ends, the one the code was typed on first, when everything one sends reaches the other. Each
    /// end names the computer it has a connection to.
    fn checked(
        typed: PairingCode,
        on: Fingerprint,
        connected_to: Fingerprint,
        shown: PairingCode,
        by: Fingerprint,
        connected_from: Fingerprint,
    ) -> [Verdict; 2] {
        let (opened, opening) = open(typed, on, connected_to);
        let (answer, at_the_shown) = answer(shown, by, connected_from, &opening).expect("answered");
        let at_the_typed = opened.proofs(&answer).expect("proofs");
        [
            at_the_typed.of_shown(at_the_shown.shown().as_ref()),
            at_the_shown.of_typed(at_the_typed.typed().as_ref()),
        ]
    }

    #[test]
    fn the_code_shown_is_right_on_both_ends() {
        let verdicts = checked(
            code(482_913),
            DESK_PC,
            STUDIO,
            code(482_913),
            STUDIO,
            DESK_PC,
        );

        assert_eq!(verdicts, [Verdict::Right; 2]);
    }

    #[test]
    fn another_code_is_wrong_on_both_ends() {
        let verdicts = checked(
            code(482_914),
            DESK_PC,
            STUDIO,
            code(482_913),
            STUDIO,
            DESK_PC,
        );

        assert_eq!(verdicts, [Verdict::Wrong; 2]);
    }

    /// The user reads the code of one computer and types it on the other, but each has a connection to a third, which
    /// passes everything on.
    #[test]
    fn the_right_code_is_wrong_through_a_computer_in_the_middle() {
        let verdicts = checked(
            code(482_913),
            DESK_PC,
            IN_THE_MIDDLE,
            code(482_913),
            STUDIO,
            IN_THE_MIDDLE,
        );

        assert_eq!(verdicts, [Verdict::Wrong; 2]);
    }

    /// The end that shows a code gets the other's proof first. One that made its code up has nothing else to send back.
    #[test]
    fn a_proof_sent_back_proves_nothing_about_the_other_end() {
        let (opened, opening) = open(code(7), DESK_PC, STUDIO);
        let (answered, at_the_shown) =
            answer(code(7), STUDIO, DESK_PC, &opening).expect("answered");
        let at_the_typed = opened.proofs(&answered).expect("proofs");

        let sent_back = at_the_typed.of_shown(at_the_typed.typed().as_ref());
        assert_eq!(sent_back, Verdict::Wrong);
        let sent_back = at_the_shown.of_typed(at_the_shown.shown().as_ref());
        assert_eq!(sent_back, Verdict::Wrong);
    }

    /// What crosses is new each time, so one check says nothing about another.
    #[test]
    fn nothing_of_one_check_comes_back_in_the_next() {
        let (first, opening) = open(code(7), DESK_PC, STUDIO);
        let (_, again) = open(code(7), DESK_PC, STUDIO);
        assert_ne!(opening, again);

        let (answered, proofs) = answer(code(7), STUDIO, DESK_PC, &opening).expect("answered");
        let (_, others) = answer(code(7), STUDIO, DESK_PC, &again).expect("answered");
        let first = first.proofs(&answered).expect("proofs");
        assert_eq!(proofs.of_typed(first.typed().as_ref()), Verdict::Right);
        assert_eq!(others.of_typed(first.typed().as_ref()), Verdict::Wrong);
    }

    #[test]
    fn bytes_that_are_no_part_of_a_check_are_refused() {
        let (opened, opening) = open(code(7), DESK_PC, STUDIO);
        let (answered, _) = answer(code(7), STUDIO, DESK_PC, &opening).expect("answered");
        // What each end sends itself, sent back to it, and a point that is not on the curve.
        let off_the_curve = |mut message: [u8; SPAKE2_MESSAGE]| {
            message[1..].copy_from_slice(&[2; 32]);
            message
        };

        assert_eq!(opened.proofs(&opening).err(), Some(NoCheck));
        for no_answer in [[0; ANSWER], [0xff; ANSWER], off_the_curve(answered)] {
            let (opened, _) = open(code(7), DESK_PC, STUDIO);
            assert_eq!(opened.proofs(&no_answer).err(), Some(NoCheck));
        }
        for no_opening in [
            [0; OPENING],
            [0xff; OPENING],
            answered,
            off_the_curve(opening),
        ] {
            let refused = answer(code(7), STUDIO, DESK_PC, &no_opening);
            assert_eq!(refused.err(), Some(NoCheck));
        }
    }

    #[test]
    fn two_fresh_codes_are_hardly_ever_the_same() {
        let codes: Vec<_> = (0..4).map(|_| fresh_code().expect("random")).collect();

        assert!(codes.iter().any(|code| *code != codes[0]), "{codes:?}");
    }
}
