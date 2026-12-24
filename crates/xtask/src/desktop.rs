//! `cargo dev`, `cargo desktop` and `cargo mac`: Burrow for the computer they run on, left in `target`, put in place or
//! opened.

use std::fs;
use std::path::{self, Path};

use anyhow::{Context as _, bail};

use crate::bundle::{self, Signing};
use crate::job::{Job, Profile};
use crate::macs;
use crate::shell::{Cmd, Machine, say, text};
use crate::signing;

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Options {
    pub(crate) profile: Profile,
    /// Left in `target` when it is not installed.
    pub(crate) install: Option<macs::Options>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Dev {
    Burrow {
        profile: Profile,
        reset_permissions: bool,
        dry_run: bool,
    },
    /// The debug build's Library: every part of the UI with sample data, without the core.
    Library,
}

/// `cargo desktop`.
pub(crate) fn desktop(job: &Job, options: &Options) -> anyhow::Result<()> {
    if cfg!(target_os = "macos") {
        return mac(job, options);
    }
    // Before the build, so what cannot be done stops it at once.
    match &options.install {
        Some(_) if !cfg!(windows) => {
            bail!("Burrow is not installed on this system yet: `cargo dev` opens it")
        }
        Some(install) if *install != macs::Options::default() => {
            bail!("hosts, --reset-permissions and --dry-run are for Macs")
        }
        _ => {}
    }
    bundle::build(job, options.profile)?;
    let built = job.program(options.profile, "burrow");
    if options.install.is_some() {
        return install_service(&built);
    }
    // cargo may keep its own (`CARGO_TARGET_DIR`), so what is left in `target` is a copy.
    let program = job
        .folder()
        .join(built.file_name().context("a program has a name")?);
    fs::copy(&built, &program).context("copying the built burrow")?;
    leave(job, &program)
}

/// `cargo mac`.
pub(crate) fn mac(job: &Job, options: &Options) -> anyhow::Result<()> {
    if !cfg!(target_os = "macos") {
        bail!("cargo mac runs only on macOS: `cargo desktop` builds Burrow for this computer");
    }
    // Before the build, so a missing identity stops it at once.
    let identity = signing::identity()?;
    let Some(install) = &options.install else {
        let signing = identity.map_or(Signing::AdHoc, Signing::Team);
        let bundle = bundle::bundle(job, options.profile, &signing)?;
        if signing == Signing::AdHoc {
            eprintln!(
                "Signed ad hoc, as the keychain has no Developer ID of team {}: \
                 macOS asks for the permissions again after every build.",
                signing::TEAM
            );
        }
        return leave(job, &bundle);
    };
    let Some(identity) = identity else {
        bail!(
            "the keychain has no Developer ID Application identity of team {}: \
             add its certificate and key, or set BURROW_SIGN_IDENTITY",
            signing::TEAM
        );
    };
    let bundle = bundle::bundle(job, options.profile, &Signing::Team(identity))?;
    macs::install(&bundle, install)
}

/// `cargo dev`. On a Mac Burrow can use the mouse and keyboard only as the one installed app (`macs`), so that is what it
/// opens there. Without the team's Developer ID, and on other systems, it is opened from where it was built.
pub(crate) fn dev(job: &Job, dev: &Dev) -> anyhow::Result<()> {
    let run = |args: &[&str]| {
        let args = [&["-p", "burrow", "--locked"], args].concat();
        Machine::ThisComputer.run(&job.cargo(&["run"], &args))
    };
    let Dev::Burrow {
        profile,
        reset_permissions,
        dry_run,
    } = *dev
    else {
        return run(&["--", "--library"]);
    };
    if cfg!(target_os = "macos") && signing::identity()?.is_some() {
        let install = macs::Options {
            hosts: Vec::new(),
            reset_permissions,
            dry_run,
        };
        return mac(
            job,
            &Options {
                profile,
                install: Some(install),
            },
        );
    }
    if reset_permissions || dry_run {
        bail!("--reset-permissions and --dry-run are for a Mac with the team's Developer ID");
    }
    if cfg!(target_os = "macos") {
        eprintln!(
            "Opened only to look at: without the Developer ID of team {} macOS keeps no permissions for it.",
            signing::TEAM
        );
    }
    match profile {
        Profile::Debug => run(&[]),
        Profile::Release => run(&["--release"]),
    }
}

/// Puts what was made in the folder of `job` into `target`, and says where.
fn leave(job: &Job, made: &Path) -> anyhow::Result<()> {
    let name = made.file_name().context("what was built has a name")?;
    let place = Path::new("target").join(name);
    job.publish(made, &place)?;
    say(path::absolute(place)?.display());
    Ok(())
}

/// Has the program put itself and its service on this PC, which takes a terminal opened with Run as administrator.
fn install_service(program: &Path) -> anyhow::Result<()> {
    let install = Cmd::new([text(program)?, "service", "install"]);
    // Read here and told again: a Windows program without a console of its own writes only where it is redirected.
    let told = Machine::ThisComputer.output(&install)?;
    let told_text = [told.stdout, told.stderr].concat();
    say(String::from_utf8_lossy(&told_text).trim());
    if !told.status.success() {
        bail!("`{install}` failed ({})", told.status);
    }
    Ok(())
}
