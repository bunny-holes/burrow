use std::fmt;

use serde::{Deserialize, Serialize};

use crate::computer::{Computer, ComputerId, ComputerName, Os};
use crate::fingerprint::Fingerprint;

/// A computer's key as people pass it on (#73): the fingerprint of its public key in full, with the name and system the
/// computer goes by. Copied on one computer and pasted on the other, or brought back over SSH, it lets two computers
/// trust each other without a code. The fingerprint is what is trusted: a connection counts only when TLS proves this
/// very fingerprint. The name and system are what the computer says of itself. It holds nothing secret.
///
/// Written as one line, `burrow-key <64 hex digits> <system> <name>`, so it survives a terminal, a chat and a clipboard.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ComputerKey {
    pub fingerprint: Fingerprint,
    pub name: ComputerName,
    pub os: Os,
}

/// Why text is not a computer's key.
#[derive(Clone, Copy, PartialEq, Eq, Debug, thiserror::Error)]
pub enum KeyError {
    #[error(
        "no Burrow key: one starts with `burrow-key` and the 64 hex digits of a fingerprint follow"
    )]
    NotAKey,
    #[error("a fingerprint is 64 hex digits, and this one is not")]
    BadFingerprint,
}

impl ComputerKey {
    /// The word a key line starts with.
    pub const TAG: &'static str = "burrow-key";
    /// The longest text read as a key: a line with a name of the longest kind, and room to spare. A pasted clipboard
    /// can be anything, so more than this is not looked into.
    pub const MAX_TEXT: usize = 512;

    /// The key of `computer`, whose fingerprint is `fingerprint`.
    pub fn of(computer: &Computer, fingerprint: Fingerprint) -> Self {
        Self {
            fingerprint,
            name: computer.name.clone(),
            os: computer.os,
        }
    }

    /// The computer this key is of, known by its fingerprint.
    pub fn computer(&self) -> Computer {
        Computer {
            id: ComputerId::from_fingerprint(self.fingerprint),
            name: self.name.clone(),
            os: self.os,
        }
    }

    /// A key as text: a key line, or a fingerprint alone, as the inspector shows it, in either case and with spaces,
    /// line breaks or colons between its digits. A fingerprint alone names no computer, so the key is of an unnamed one
    /// of an unknown system, until something says more.
    pub fn parse(text: &str) -> Result<Self, KeyError> {
        let text = text.trim();
        if text.len() > Self::MAX_TEXT {
            return Err(KeyError::NotAKey);
        }
        let mut words = text.split_whitespace();
        if words.next() == Some(Self::TAG) {
            let fingerprint = words
                .next()
                .and_then(Fingerprint::from_hex)
                .ok_or(KeyError::BadFingerprint)?;
            let os = words.next().map_or(Os::Other, os_from_word);
            let name = words.collect::<Vec<_>>().join(" ");
            return Ok(Self {
                fingerprint,
                name: ComputerName::from_claim(&name).unwrap_or_else(ComputerName::unnamed),
                os,
            });
        }
        let digits: String = text
            .chars()
            .filter(|c| !c.is_whitespace() && *c != ':')
            .collect();
        let fingerprint = Fingerprint::from_hex(&digits).ok_or(if looks_like_hex(&digits) {
            KeyError::BadFingerprint
        } else {
            KeyError::NotAKey
        })?;
        Ok(Self {
            fingerprint,
            name: ComputerName::unnamed(),
            os: Os::Other,
        })
    }
}

impl fmt::Display for ComputerKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} {} {}",
            Self::TAG,
            self.fingerprint,
            os_word(self.os),
            self.name
        )
    }
}

fn looks_like_hex(digits: &str) -> bool {
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn os_word(os: Os) -> &'static str {
    match os {
        Os::Mac => "mac",
        Os::Windows => "windows",
        Os::Linux => "linux",
        Os::Other => "other",
    }
}

/// A word a newer Burrow may know and this one does not is a system it cannot name.
fn os_from_word(word: &str) -> Os {
    match word.to_ascii_lowercase().as_str() {
        "mac" => Os::Mac,
        "windows" => Os::Windows,
        "linux" => Os::Linux,
        _ => Os::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn fingerprint() -> Fingerprint {
        Fingerprint::from_sha256(std::array::from_fn(|n| {
            u8::try_from(n * 7).expect("below 256")
        }))
    }

    fn studio() -> ComputerKey {
        ComputerKey {
            fingerprint: fingerprint(),
            name: ComputerName::from_claim("studio mac").expect("a test name is valid"),
            os: Os::Mac,
        }
    }

    #[test]
    fn a_key_is_one_line_of_its_tag_fingerprint_system_and_name() {
        assert_eq!(
            studio().to_string(),
            "burrow-key 00070e151c232a31383f464d545b626970777e858c939aa1a8afb6bdc4cbd2d9 mac studio mac"
        );
    }

    #[test]
    fn a_key_line_reads_back_as_the_same_key() {
        let key = studio();
        assert_eq!(ComputerKey::parse(&key.to_string()), Ok(key.clone()));
        assert_eq!(
            ComputerKey::parse(&format!("\n  {key}  \r\n")),
            Ok(key),
            "what a terminal adds around it"
        );
    }

    #[test]
    fn a_fingerprint_alone_is_the_key_of_an_unnamed_computer() {
        let shown =
            "0007 0e15 1c23 2a31\n383f 464d 545b 6269\n7077 7e85 8c93 9aa1\na8af b6bd c4cb d2d9";
        let key = ComputerKey::parse(shown).expect("the inspector's fingerprint is a key");
        assert_eq!(key.fingerprint, fingerprint());
        assert_eq!(key.name, ComputerName::unnamed());
        assert_eq!(key.os, Os::Other);
        assert_eq!(
            ComputerKey::parse(&shown.to_uppercase().replace(' ', ":")).map(|key| key.fingerprint),
            Ok(fingerprint()),
            "in capitals, with colons"
        );
    }

    #[test]
    fn a_key_line_without_a_system_or_a_name_is_of_an_unnamed_computer() {
        let line = format!("burrow-key {}", fingerprint());
        let key = ComputerKey::parse(&line).expect("a fingerprint is enough");
        assert_eq!(key.name, ComputerName::unnamed());
        assert_eq!(key.os, Os::Other);
        let newer = format!("burrow-key {} amiga desk", fingerprint());
        assert_eq!(
            ComputerKey::parse(&newer).map(|key| key.os),
            Ok(Os::Other),
            "a system this build does not know"
        );
    }

    #[test]
    fn what_is_not_a_whole_fingerprint_is_no_key() {
        let short = format!("burrow-key {}", &fingerprint().to_string()[..63]);
        assert_eq!(ComputerKey::parse(&short), Err(KeyError::BadFingerprint));
        assert_eq!(
            ComputerKey::parse("burrow-key"),
            Err(KeyError::BadFingerprint)
        );
        assert_eq!(
            ComputerKey::parse(&fingerprint().to_string()[..62]),
            Err(KeyError::BadFingerprint),
            "a fingerprint cut short is never a shorter id"
        );
        for text in ["", "hello", "ssh-ed25519 AAAAC3Nza studio", "482 913"] {
            assert!(ComputerKey::parse(text).is_err(), "{text:?}");
        }
        assert_eq!(
            ComputerKey::parse(&format!("{} {}", studio(), "x".repeat(600))),
            Err(KeyError::NotAKey),
            "a long clipboard"
        );
    }

    #[test]
    fn a_name_in_a_key_is_cleaned_as_any_claimed_name() {
        let line = format!("burrow-key {} windows  desk\u{7}-pc ", fingerprint());
        let key = ComputerKey::parse(&line).expect("a key with a dirty name");
        assert_eq!(key.name.as_str(), "desk-pc");
        assert_eq!(key.os, Os::Windows);
    }

    #[test]
    fn the_key_of_a_computer_is_of_that_computer() {
        let key = studio();
        let computer = key.computer();
        assert!(computer.id.is_fingerprint(key.fingerprint));
        assert_eq!(ComputerKey::of(&computer, key.fingerprint), key);
    }

    proptest! {
        #[test]
        fn every_key_reads_back_from_its_line(digest in any::<[u8; 32]>(), name in any::<String>()) {
            let key = ComputerKey {
                fingerprint: Fingerprint::from_sha256(digest),
                name: ComputerName::from_claim(&name).unwrap_or_else(ComputerName::unnamed),
                os: Os::Linux,
            };
            let read = ComputerKey::parse(&key.to_string()).expect("a key line is a key");
            prop_assert_eq!(read.fingerprint, key.fingerprint);
            prop_assert_eq!(read.os, key.os);
            // Runs of spaces inside a name are read as one.
            prop_assert_eq!(
                read.name.as_str(),
                key.name.as_str().split_whitespace().collect::<Vec<_>>().join(" ")
            );
        }
    }
}
