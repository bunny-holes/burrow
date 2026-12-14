//! What a Burrow tried on a Mac is signed with: the team's Developer ID. macOS keeps Accessibility and Input Monitoring
//! for the bundle id and that signature, so every build signed this way keeps what the one before it was given.

use std::env;

use anyhow::bail;

use crate::shell::{Cmd, Machine};

/// Burrow's bundle id, the same for debug and release builds. Keep equal to `APP_ID` in `crates/burrow/src/desk.rs`.
pub(crate) const APP_ID: &str = "io.github.bunny-holes.burrow";

/// The team whose Developer ID signs Burrow.
pub(crate) const TEAM: &str = "FN2KZ2J47B";

/// How `security find-identity` and `codesign` name a Developer ID Application certificate.
const DEVELOPER_ID: &str = "Developer ID Application: ";

/// The code requirement a build signed with the team's Developer ID meets, as `codesign -d -r-` shows it: the bundle id,
/// a certificate from Apple, a Developer ID Application leaf (the extension Apple marks that kind with), and the team.
/// An ad hoc signature, another team or another kind of certificate (Apple Development, Apple Distribution) does not.
pub(crate) fn requirement() -> String {
    format!(
        "identifier \"{APP_ID}\" and anchor apple generic \
         and certificate leaf[field.1.2.840.113635.100.6.1.13] and certificate leaf[subject.OU] = \"{TEAM}\""
    )
}

/// Checks the signature of `bundle` strictly, and against [`requirement`].
pub(crate) fn verify(bundle: &str) -> Cmd {
    Cmd::new([
        "codesign".to_owned(),
        "--verify".to_owned(),
        "--strict".to_owned(),
        format!("--test-requirement=={}", requirement()),
        bundle.to_owned(),
    ])
}

/// Checks that `bundle` on `machine` is signed with the team's Developer ID, and says by whom; when it is not, says why.
pub(crate) fn check(machine: &Machine, bundle: &str) -> anyhow::Result<Signature> {
    let shown = machine.output(&Cmd::new(["codesign", "--display", "--verbose=2", bundle]))?;
    let signature = Signature::read(&String::from_utf8_lossy(&shown.stderr));
    if machine.succeeds(&verify(bundle))? {
        if let Some(problem) = signature.problem() {
            bail!("{machine}: {bundle}: {problem}");
        }
        return Ok(signature);
    }
    let problem = signature.problem().unwrap_or_else(|| {
        format!(
            "its signature does not hold or does not meet `{}`",
            requirement()
        )
    });
    bail!("{machine}: {bundle}: {problem}")
}

/// The identity to sign with: `BURROW_SIGN_IDENTITY`, or else the team's one Developer ID Application in the keychain.
pub(crate) fn identity() -> anyhow::Result<String> {
    if let Ok(identity) = env::var("BURROW_SIGN_IDENTITY")
        && !identity.is_empty()
    {
        return Ok(identity);
    }
    let listing = Machine::ThisMac.read(&Cmd::new([
        "security",
        "find-identity",
        "-v",
        "-p",
        "codesigning",
    ]))?;
    developer_id(&listing)
}

/// The hash of the team's one Developer ID Application identity in what `security find-identity -v` lists.
fn developer_id(listing: &str) -> anyhow::Result<String> {
    let mut found: Vec<&str> = listing.lines().filter_map(developer_id_hash).collect();
    found.sort_unstable();
    found.dedup();
    match found.as_slice() {
        [hash] => Ok((*hash).to_owned()),
        [] => bail!(
            "the keychain has no Developer ID Application identity of team {TEAM}: \
             add its certificate and key, or set BURROW_SIGN_IDENTITY"
        ),
        several => bail!(
            "the keychain has {} Developer ID Application identities of team {TEAM}: \
             set BURROW_SIGN_IDENTITY to the hash of the one to sign with",
            several.len()
        ),
    }
}

/// The hash in a line `  4) <hash> "Developer ID Application: <name> (<team>)"` when the identity is the team's.
fn developer_id_hash(line: &str) -> Option<&str> {
    let (_, identity) = line.trim_start().split_once(") ")?;
    let (hash, name) = identity.split_once(' ')?;
    let name = name.strip_prefix('"')?.strip_suffix('"')?;
    let ours = hash.len() == 40
        && hash.chars().all(|c| c.is_ascii_hexdigit())
        && name.starts_with(DEVELOPER_ID)
        && name.ends_with(&format!("({TEAM})"));
    ours.then_some(hash)
}

/// What `codesign --display --verbose=2` says about a signature.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Signature {
    pub(crate) identifier: Option<String>,
    /// The certificate it was signed with, the first `Authority`.
    pub(crate) authority: Option<String>,
    pub(crate) team: Option<String>,
    pub(crate) ad_hoc: bool,
}

impl Signature {
    fn read(display: &str) -> Self {
        let field = |key: &str| {
            display
                .lines()
                .find_map(|line| line.strip_prefix(key))
                .map(str::to_owned)
        };
        Self {
            identifier: field("Identifier="),
            authority: field("Authority="),
            team: field("TeamIdentifier=").filter(|team| team != "not set"),
            ad_hoc: display.lines().any(|line| line == "Signature=adhoc"),
        }
    }

    /// Why macOS would not keep the permissions of the last build for this one, if it would not.
    fn problem(&self) -> Option<String> {
        if self.identifier.is_none() {
            return Some("it is not signed".to_owned());
        }
        if self.ad_hoc {
            return Some(
                "it is signed ad hoc, so macOS would keep its permissions for this one build only"
                    .to_owned(),
            );
        }
        if self.identifier.as_deref() != Some(APP_ID) {
            return Some(format!(
                "it is signed as {}, not {APP_ID}",
                self.identifier.as_deref().unwrap_or_default()
            ));
        }
        if self.team.as_deref() != Some(TEAM) {
            return Some(format!(
                "it is signed for team {}, not {TEAM}",
                self.team.as_deref().unwrap_or("none")
            ));
        }
        match self.authority.as_deref() {
            Some(authority) if authority.starts_with(DEVELOPER_ID) => None,
            authority => Some(format!(
                "it is signed with {}, not a Developer ID Application",
                authority.unwrap_or("no certificate")
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH_A: &str = "0123456789ABCDEF0123456789ABCDEF01234567";
    const HASH_B: &str = "89ABCDEF0123456789ABCDEF0123456789ABCDEF";

    fn listing(identities: &[(&str, &str)]) -> String {
        let mut lines: Vec<String> = identities
            .iter()
            .enumerate()
            .map(|(n, (hash, name))| format!("  {}) {hash} \"{name}\"", n + 1))
            .collect();
        lines.push(format!("     {} valid identities found", identities.len()));
        lines.join("\n")
    }

    #[test]
    fn the_teams_developer_id_is_picked_among_others() -> anyhow::Result<()> {
        let found = listing(&[
            (HASH_B, "Apple Development: Someone (V3GLD9MGX3)"),
            (HASH_B, "Apple Distribution: Someone (FN2KZ2J47B)"),
            (HASH_A, "Developer ID Application: Someone (FN2KZ2J47B)"),
            (
                HASH_B,
                "Developer ID Application: Someone Else (AAAAAAAAAA)",
            ),
        ]);
        assert_eq!(developer_id(&found)?, HASH_A);
        Ok(())
    }

    #[test]
    fn the_same_identity_listed_twice_is_one() -> anyhow::Result<()> {
        let name = "Developer ID Application: Someone (FN2KZ2J47B)";
        assert_eq!(
            developer_id(&listing(&[(HASH_A, name), (HASH_A, name)]))?,
            HASH_A
        );
        Ok(())
    }

    #[test]
    fn none_or_several_are_refused() {
        let none = developer_id(&listing(&[(
            HASH_A,
            "Apple Development: Someone (FN2KZ2J47B)",
        )]));
        assert!(none.is_err_and(|error| error.to_string().contains("has no Developer ID")));
        let name = "Developer ID Application: Someone (FN2KZ2J47B)";
        let several = developer_id(&listing(&[(HASH_A, name), (HASH_B, name)]));
        assert!(several.is_err_and(|error| error.to_string().contains("has 2 Developer ID")));
    }

    const DEVELOPER_ID_SIGNED: &str = "Executable=/Applications/Burrow.app/Contents/MacOS/burrow
Identifier=io.github.bunny-holes.burrow
Format=app bundle with Mach-O thin (arm64)
Signature size=4662
Authority=Developer ID Application: Someone (FN2KZ2J47B)
Authority=Developer ID Certification Authority
Authority=Apple Root CA
TeamIdentifier=FN2KZ2J47B
";

    #[test]
    fn a_developer_id_signature_of_the_team_is_kept() {
        let signature = Signature::read(DEVELOPER_ID_SIGNED);
        assert_eq!(
            signature,
            Signature {
                identifier: Some(APP_ID.to_owned()),
                authority: Some("Developer ID Application: Someone (FN2KZ2J47B)".to_owned()),
                team: Some(TEAM.to_owned()),
                ad_hoc: false,
            }
        );
        assert_eq!(signature.problem(), None);
    }

    #[test]
    fn an_ad_hoc_signature_is_named() {
        let signature = Signature::read(
            "Identifier=io.github.bunny-holes.burrow\nSignature=adhoc\nTeamIdentifier=not set\n",
        );
        assert_eq!(signature.team, None);
        assert!(
            signature
                .problem()
                .is_some_and(|problem| problem.contains("ad hoc"))
        );
    }

    #[test]
    fn another_team_or_kind_of_certificate_is_named() {
        let other_team = Signature::read(&DEVELOPER_ID_SIGNED.replace("FN2KZ2J47B", "AAAAAAAAAA"));
        assert!(
            other_team
                .problem()
                .is_some_and(|problem| problem.contains("team AAAAAAAAAA"))
        );
        let development = Signature::read(
            &DEVELOPER_ID_SIGNED.replace("Developer ID Application:", "Apple Development:"),
        );
        assert!(
            development
                .problem()
                .is_some_and(|problem| problem.contains("Apple Development"))
        );
        assert!(
            Signature::read("")
                .problem()
                .is_some_and(|problem| problem.contains("not signed"))
        );
    }

    #[test]
    fn the_requirement_names_the_app_and_the_team() {
        let requirement = requirement();
        assert!(requirement.contains("identifier \"io.github.bunny-holes.burrow\""));
        assert!(requirement.contains("certificate leaf[subject.OU] = \"FN2KZ2J47B\""));
        assert_eq!(
            verify("/Applications/Burrow.app").to_string(),
            format!(
                "codesign --verify --strict '--test-requirement=={requirement}' /Applications/Burrow.app"
            )
        );
    }
}
