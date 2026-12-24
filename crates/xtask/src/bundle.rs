//! Burrow.app: builds `burrow`, wraps it in a bundle and signs that, all in the folder of the job. GPUI on macOS reads
//! the bundle's identifier instead of `set_app_identity`, so OS notifications only work from a bundle; and macOS keeps
//! the permissions for a bundle signed with the team's Developer ID (`signing`).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};

use crate::job::{Job, Profile};
use crate::shell::{Cmd, Machine, text};
use crate::signing::{self, APP_ID};

/// The app's name, the same for both profiles.
const APP_NAME: &str = "Burrow";

/// The sizes the Dock and Finder ask the icon for, each also at twice the size.
const ICON_SIZES: [u32; 5] = [16, 32, 128, 256, 512];

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Signing {
    /// With this identity of the team (`signing::identity`): every bundle used on a Mac.
    Team(String),
    /// A signature that changes with every build, so macOS asks for the permissions again each time. Only for the
    /// previews, which are built where there is no identity.
    AdHoc,
}

/// Builds, wraps, signs and checks the bundle, and gives its full path in the folder of `job`.
pub(crate) fn bundle(job: &Job, profile: Profile, signing: &Signing) -> anyhow::Result<PathBuf> {
    build(job, profile)?;
    let bundle = job.folder().join(format!("{APP_NAME}.app"));
    wrap(job, profile, &bundle, numbers(&version()?)?)?;
    match signing {
        Signing::Team(identity) => {
            sign(text(&bundle)?, identity)?;
            let signature = signing::check(&Machine::ThisComputer, text(&bundle)?)?;
            eprintln!(
                "Signed with {} (team {}).",
                signature.authority.as_deref().unwrap_or_default(),
                signing::TEAM
            );
        }
        Signing::AdHoc => sign(text(&bundle)?, "-")?,
    }
    Ok(bundle)
}

/// Builds the program `burrow` in the folder of `job`.
pub(crate) fn build(job: &Job, profile: Profile) -> anyhow::Result<()> {
    let mut args = vec!["-p", "burrow", "--locked"];
    if profile == Profile::Release {
        args.push("--release");
    }
    Machine::ThisComputer.run(&job.cargo(&["build"], &args))
}

/// Burrow's version, as in `2.0.0-next.1`.
pub(crate) fn version() -> anyhow::Result<String> {
    let pkgid = Cmd::new(["cargo", "pkgid", "-p", "burrow", "--locked"]);
    version_in(Machine::ThisComputer.read(&pkgid)?.trim())
}

/// Puts the built binary, the Info.plist, `PkgInfo` and the icon into a new `bundle`.
fn wrap(job: &Job, profile: Profile, bundle: &Path, version: &str) -> anyhow::Result<()> {
    let contents = bundle.join("Contents");
    fs::create_dir_all(contents.join("MacOS"))?;
    fs::copy(
        job.program(profile, "burrow"),
        contents.join("MacOS/burrow"),
    )
    .context("copying the built burrow")?;
    let template = fs::read_to_string("crates/burrow/macos/Info.plist")?;
    fs::write(contents.join("Info.plist"), info_plist(&template, version))?;
    fs::write(contents.join("PkgInfo"), "APPL????")?;
    let resources = contents.join("Resources");
    fs::create_dir_all(&resources)?;
    icon(job, &resources)?;
    Machine::ThisComputer.run(&Cmd::new([
        "plutil",
        "-lint",
        text(&contents.join("Info.plist"))?,
    ]))
}

/// Renders `icon.svg` at every size into `Burrow.icns`. sips reads SVG, so no other tool is needed.
fn icon(job: &Job, resources: &Path) -> anyhow::Result<()> {
    let iconset = job.folder().join(format!("{APP_NAME}.iconset"));
    fs::create_dir(&iconset)?;
    for size in ICON_SIZES {
        for (scale, suffix) in [(1, ""), (2, "@2x")] {
            let pixels = (size * scale).to_string();
            let png = iconset.join(format!("icon_{size}x{size}{suffix}.png"));
            let sips = [
                "sips",
                "-s",
                "format",
                "png",
                "-z",
                &pixels,
                &pixels,
                "crates/burrow/macos/icon.svg",
                "--out",
                text(&png)?,
            ];
            // sips names every file it writes on stdout; only a failure matters.
            if !Machine::ThisComputer.succeeds(&Cmd::new(sips))? {
                bail!("sips could not render the icon at {pixels} pixels");
            }
        }
    }
    let icns = resources.join(format!("{APP_NAME}.icns"));
    Machine::ThisComputer.run(&Cmd::new([
        "iconutil",
        "--convert",
        "icns",
        text(&iconset)?,
        "--output",
        text(&icns)?,
    ]))
}

fn sign(bundle: &str, identity: &str) -> anyhow::Result<()> {
    let here = Machine::ThisComputer;
    here.run(&Cmd::new([
        "codesign",
        "--force",
        "--sign",
        identity,
        "--identifier",
        APP_ID,
        "--timestamp=none",
        bundle,
    ]))?;
    here.run(&Cmd::new([
        "codesign",
        "--verify",
        "--strict",
        "--verbose=2",
        bundle,
    ]))
}

/// The Info.plist from the template in `crates/burrow/macos`, for `version`.
fn info_plist(template: &str, version: &str) -> String {
    template
        .replace("@VERSION@", version)
        .replace("@APP_ID@", APP_ID)
        .replace("@APP_NAME@", APP_NAME)
}

/// The version in what `cargo pkgid` says: `…#2.0.0-next.1`, or `…#burrow@2.0.0-next.1`.
fn version_in(pkgid: &str) -> anyhow::Result<String> {
    let version = pkgid.rsplit(['#', '@']).next().unwrap_or_default();
    numbers(version).with_context(|| format!("cannot read a version from `{pkgid}`"))?;
    Ok(version.to_owned())
}

/// The dotted numbers of a version, which are all a bundle takes: `2.0.0-next.1` is `2.0.0`.
fn numbers(version: &str) -> anyhow::Result<&str> {
    let numbers = version.split('-').next().unwrap_or_default();
    let numeric = numbers
        .split('.')
        .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()));
    if !numeric {
        bail!("`{version}` does not begin with dotted numbers");
    }
    Ok(numbers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bundle_takes_the_numbers_of_the_version_alone() -> anyhow::Result<()> {
        let version = version_in("path+file:///src/burrow/crates/burrow#2.0.0-next.1")?;
        assert_eq!(version, "2.0.0-next.1");
        assert_eq!(numbers(&version)?, "2.0.0");
        assert_eq!(
            version_in("path+file:///src/burrow/crates/bin#burrow@2.1.3")?,
            "2.1.3"
        );
        Ok(())
    }

    #[test]
    fn a_version_without_numbers_is_refused() {
        assert!(version_in("path+file:///src/burrow#next").is_err());
        assert!(version_in("path+file:///src/burrow#2..0").is_err());
        assert!(version_in("").is_err());
    }

    #[test]
    fn the_info_plist_takes_the_version_id_and_name() -> anyhow::Result<()> {
        let template = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../burrow/macos/Info.plist"),
        )?;
        let plist = info_plist(&template, "2.0.0");
        assert!(
            !plist.contains("@VERSION@")
                && !plist.contains("@APP_ID@")
                && !plist.contains("@APP_NAME@")
        );
        assert!(plist.contains(
            "<key>CFBundleIdentifier</key>\n\t<string>io.github.bunny-holes.burrow</string>"
        ));
        assert!(plist.contains("<key>CFBundleShortVersionString</key>\n\t<string>2.0.0</string>"));
        assert!(plist.contains("<key>CFBundleName</key>\n\t<string>Burrow</string>"));
        Ok(())
    }
}
