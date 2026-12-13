//! `cargo xtask bundle`: builds `burrow` and wraps it in `target/<profile>/Burrow.app`, then signs it. GPUI on macOS
//! reads the bundle's identifier instead of `set_app_identity`, so OS notifications only work from a bundle; and macOS
//! keeps the permissions for a bundle signed with the team's Developer ID (`signing`).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};

use crate::shell::{Cmd, Machine};
use crate::signing::{self, APP_ID};

/// The app's name, the same for both profiles.
const APP_NAME: &str = "Burrow";

/// The sizes the Dock and Finder ask the icon for, each also at twice the size.
const ICON_SIZES: [u32; 5] = [16, 32, 128, 256, 512];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Profile {
    Debug,
    Release,
}

impl Profile {
    fn name(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Release => "release",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Signing {
    /// The team's Developer ID, from `BURROW_SIGN_IDENTITY` or the keychain: every bundle tried on a Mac.
    Team,
    /// A signature that changes with every build, so macOS asks for the permissions again each time. Only for the
    /// preview workflow, which has no identity.
    AdHoc,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Options {
    pub(crate) profile: Profile,
    pub(crate) signing: Signing,
}

/// Builds, wraps, signs and checks the bundle, and gives its full path.
pub(crate) fn bundle(options: Options) -> anyhow::Result<PathBuf> {
    if !cfg!(target_os = "macos") {
        bail!("cargo xtask bundle runs only on macOS");
    }
    // Before the build, so a missing identity stops it at once.
    let identity = match options.signing {
        Signing::Team => Some(signing::identity()?),
        Signing::AdHoc => None,
    };
    let here = Machine::ThisMac;
    let mut build = vec!["cargo", "build", "-p", "burrow", "--locked"];
    if options.profile == Profile::Release {
        build.push("--release");
    }
    here.run(&Cmd::new(build))?;
    let pkgid = here.read(&Cmd::new(["cargo", "pkgid", "-p", "burrow", "--locked"]))?;
    let version = numeric_version(pkgid.trim())?;

    let target = Path::new("target").join(options.profile.name());
    let bundle = target.join(format!("{APP_NAME}.app"));
    wrap(&target, &bundle, &version)?;
    let bundle = text(&bundle)?;
    if let Some(identity) = identity {
        sign(bundle, &identity)?;
        let signature = signing::check(&here, bundle)?;
        eprintln!(
            "Signed with {} (team {}).",
            signature.authority.as_deref().unwrap_or_default(),
            signing::TEAM
        );
    } else {
        sign(bundle, "-")?;
        eprintln!(
            "Signed ad hoc: macOS asks for the permissions again after every build. \
             To try a build on a Mac, use `cargo xtask try`."
        );
    }
    Ok(fs::canonicalize(bundle)?)
}

/// Puts the built binary, the Info.plist, `PkgInfo` and the icon into a new `bundle`.
fn wrap(target: &Path, bundle: &Path, version: &str) -> anyhow::Result<()> {
    if bundle.exists() {
        fs::remove_dir_all(bundle)?;
    }
    let contents = bundle.join("Contents");
    fs::create_dir_all(contents.join("MacOS"))?;
    fs::copy(target.join("burrow"), contents.join("MacOS/burrow"))
        .context("copying the built burrow")?;
    let template = fs::read_to_string("crates/burrow/macos/Info.plist")?;
    fs::write(contents.join("Info.plist"), info_plist(&template, version))?;
    fs::write(contents.join("PkgInfo"), "APPL????")?;
    let resources = contents.join("Resources");
    fs::create_dir_all(&resources)?;
    icon(target, &resources)?;
    Machine::ThisMac.run(&Cmd::new([
        "plutil",
        "-lint",
        text(&contents.join("Info.plist"))?,
    ]))
}

/// Renders `icon.svg` at every size into `Burrow.icns`. sips reads SVG, so no other tool is needed.
fn icon(target: &Path, resources: &Path) -> anyhow::Result<()> {
    let iconset = target.join(format!("{APP_NAME}.iconset"));
    if iconset.exists() {
        fs::remove_dir_all(&iconset)?;
    }
    fs::create_dir_all(&iconset)?;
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
            if !Machine::ThisMac.succeeds(&Cmd::new(sips))? {
                bail!("sips could not render the icon at {pixels} pixels");
            }
        }
    }
    let icns = resources.join(format!("{APP_NAME}.icns"));
    Machine::ThisMac.run(&Cmd::new([
        "iconutil",
        "--convert",
        "icns",
        text(&iconset)?,
        "--output",
        text(&icns)?,
    ]))?;
    Ok(fs::remove_dir_all(iconset)?)
}

fn sign(bundle: &str, identity: &str) -> anyhow::Result<()> {
    let here = Machine::ThisMac;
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

/// The dotted numbers a bundle wants, from what `cargo pkgid` says: `…#2.0.0-next.1` (or `…@2.0.0-next.1`) is
/// `2.0.0`.
fn numeric_version(pkgid: &str) -> anyhow::Result<String> {
    let version = pkgid.rsplit(['#', '@']).next().unwrap_or_default();
    let numbers = version.split('-').next().unwrap_or_default();
    let numeric = !numbers.is_empty()
        && numbers
            .split('.')
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()));
    if !numeric {
        bail!("cannot read a numeric version from `{pkgid}`");
    }
    Ok(numbers.to_owned())
}

fn text(path: &Path) -> anyhow::Result<&str> {
    path.to_str()
        .with_context(|| format!("{} is not UTF-8", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_drops_what_follows_the_numbers() -> anyhow::Result<()> {
        assert_eq!(
            numeric_version("path+file:///src/burrow/crates/burrow#2.0.0-next.1")?,
            "2.0.0"
        );
        assert_eq!(
            numeric_version("path+file:///src/burrow/crates/bin#burrow@2.1.3")?,
            "2.1.3"
        );
        Ok(())
    }

    #[test]
    fn a_version_without_numbers_is_refused() {
        assert!(numeric_version("path+file:///src/burrow#next").is_err());
        assert!(numeric_version("path+file:///src/burrow#2..0").is_err());
        assert!(numeric_version("").is_err());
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
