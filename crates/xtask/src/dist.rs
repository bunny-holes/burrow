//! `cargo xtask dist` makes the native release package for this platform. The publishing job signs the combined checksums.

use std::fs;
use std::path::{self, Path};

use anyhow::{Context as _, bail, ensure};

use crate::builds::{self, Profile};
use crate::bundle::{self, Signing};
use crate::job::Job;
use crate::shell::{Cmd, Machine, say, text};

/// Makes them, for `tag` when one is given: then it has to be the tag of this version, on a commit of `main`.
pub(crate) fn dist(job: &Job, tag: Option<&str>) -> anyhow::Result<()> {
    if !cfg!(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(windows, target_arch = "x86_64")
    )) {
        bail!("Burrow packages are built on Apple silicon Macs and Windows x64");
    }
    let here = Machine::ThisComputer;
    let version = bundle::version()?;
    ensure!(
        can_publish(&version),
        "{version} must be a stable 2.x version or a numbered 2.0.0 preview"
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

    let files = job.folder().join("dist");
    fs::create_dir(&files)?;
    let place = Path::new("target/dist");
    if cfg!(windows) {
        let program = builds::burrow(job, Profile::Release)?;
        let exe = format!("burrow-{version}-windows-x64.exe");
        fs::rename(program, files.join(&exe))?;
        job.publish(&files, place)?;
        say(path::absolute(place.join(exe))?.display());
        return Ok(());
    }

    let bundle = bundle::bundle(job, Profile::Release, &Signing::Distribution)?;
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

    job.publish(&files, place)?;
    let place = path::absolute(place)?;
    for file in [&zip, "sums.txt"] {
        say(place.join(file).display());
    }
    Ok(())
}

/// Published versions have canonical names, so build metadata cannot alias another asset.
fn can_publish(version: &str) -> bool {
    let Ok(parsed) = semver::Version::parse(version) else {
        return false;
    };
    if parsed.major != 2 || !parsed.build.is_empty() {
        return false;
    }
    parsed.pre.is_empty()
        || version
            .strip_prefix("2.0.0-next.")
            .is_some_and(|number| number.parse::<u64>().is_ok())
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
    fn the_release_and_numbered_previews_have_separate_tags() {
        assert!(can_publish("2.0.0") && can_publish("2.0.1"));
        assert!(can_publish("2.0.0-next.1") && can_publish("2.0.0-next.12"));
        for other in [
            "2.0.0+local",
            "2.0.0-next.01",
            "2.0.0-next",
            "2.0.0-next.",
            "2.0.0-next.1a",
            "2.1.0-next.1",
        ] {
            assert!(!can_publish(other), "{other}");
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
