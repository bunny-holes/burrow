//! `cargo xtask dist`: the files of a preview, in `target/dist`: the ZIP for Macs with Apple silicon, signed ad hoc,
//! and `sums.txt`. `.github/workflows/preview.yml` runs it, and publishes them for a tag.

use std::fs;
use std::path::{self, Path};

use anyhow::{Context as _, bail, ensure};

use crate::builds::Profile;
use crate::bundle::{self, Signing};
use crate::job::Job;
use crate::shell::{Cmd, Machine, say, text};

/// Makes them, for `tag` when one is given: then it has to be the tag of this version, on a commit of `main`.
pub(crate) fn dist(job: &Job, tag: Option<&str>) -> anyhow::Result<()> {
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        bail!(
            "cargo xtask dist runs only on a Mac with Apple silicon, the one computer there are previews for"
        );
    }
    let here = Machine::ThisComputer;
    let version = bundle::version()?;
    ensure!(
        is_preview(&version),
        "{version} is no preview, as 2.0.0-next.1 is"
    );
    if let Some(tag) = tag {
        ensure!(
            tag == format!("v{version}"),
            "the tag {tag} is not of this version, {version}"
        );
        let on_main = ["git", "merge-base", "--is-ancestor", "HEAD", "origin/main"];
        ensure!(
            here.succeeds(&Cmd::new(on_main))?,
            "the commit of {tag} is not on main"
        );
    }

    let bundle = bundle::bundle(job, Profile::Release, &Signing::AdHoc)?;
    let files = job.folder().join("dist");
    fs::create_dir(&files)?;
    let zip = format!("burrow-{version}-macos-arm64.zip");
    let packed = files.join(&zip);
    let (bundle, packed) = (text(&bundle)?, text(&packed)?);
    here.run(&Cmd::new([
        "ditto",
        "-c",
        "-k",
        "--keepParent",
        bundle,
        packed,
    ]))?;
    let summed = here.read(&Cmd::new(["shasum", "-a", "256", packed]))?;
    fs::write(files.join("sums.txt"), sums(&summed, &zip)?)?;

    let place = Path::new("target/dist");
    job.publish(&files, place)?;
    let place = path::absolute(place)?;
    for file in [&zip, "sums.txt"] {
        say(place.join(file).display());
    }
    Ok(())
}

/// Whether `version` is `2.0.0-next.N`.
fn is_preview(version: &str) -> bool {
    version
        .strip_prefix("2.0.0-next.")
        .is_some_and(|number| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()))
}

/// The line for `file` in `sums.txt`, from what `shasum` said of it: the digest and the bare name, so that
/// `shasum --check` finds the file beside it.
fn sums(summed: &str, file: &str) -> anyhow::Result<String> {
    let digest = summed
        .split_whitespace()
        .next()
        .filter(|digest| digest.len() == 64 && digest.chars().all(|c| c.is_ascii_hexdigit()))
        .with_context(|| format!("shasum gave no digest of {file}"))?;
    Ok(format!("{digest}  {file}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_numbered_preview_is_one() {
        assert!(is_preview("2.0.0-next.1") && is_preview("2.0.0-next.12"));
        for other in [
            "2.0.0",
            "2.0.0-next",
            "2.0.0-next.",
            "2.0.0-next.1a",
            "2.1.0-next.1",
        ] {
            assert!(!is_preview(other), "{other}");
        }
    }

    #[test]
    fn the_sums_name_the_file_alone() -> anyhow::Result<()> {
        let digest = "0123456789abcdef".repeat(4);
        let summed = format!("{digest}  /src/target/jobs/1/dist/burrow.zip\n");
        assert_eq!(
            sums(&summed, "burrow.zip")?,
            format!("{digest}  burrow.zip\n")
        );
        assert!(sums("shasum: burrow.zip: No such file", "burrow.zip").is_err());
        Ok(())
    }
}
