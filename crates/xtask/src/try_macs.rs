//! `cargo xtask try`: the one way to try a build on real Macs. It signs one bundle with the team's Developer ID, makes
//! it the only Burrow on this Mac and on each host, opens it, and says per Mac which permissions it has. macOS gives
//! the permissions to the app that asks, so trying anything else (`target/debug/burrow`, a second copy) leaves stray
//! entries in System Settings and permissions that seem not to stick.

use std::env;

use crate::bundle::{self, Profile, Signing};
use crate::install::{self, Choices, Facts, INSTALLED, Source, Step};
use crate::shell::{Cmd, Machine, say};

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Options {
    pub(crate) profile: Profile,
    pub(crate) reset_permissions: bool,
    /// Build and sign, read what is on each Mac, and only print the rest.
    pub(crate) dry_run: bool,
    pub(crate) hosts: Vec<String>,
}

pub(crate) fn try_macs(options: &Options) -> anyhow::Result<()> {
    let built = bundle::bundle(bundle::Options {
        profile: options.profile,
        signing: Signing::Team,
    })?;
    let built = built.to_string_lossy().into_owned();
    let here = Machine::ThisMac;
    let choices = Choices {
        reset_permissions: options.reset_permissions,
        log_level: env::var("BURROW_LOG")
            .ok()
            .filter(|level| !level.is_empty()),
        stamp: here
            .read(&Cmd::new(["date", "-u", "+%Y%m%dT%H%M%SZ"]))?
            .trim()
            .to_owned(),
    };
    say(format!("Signed bundle: {built}"));

    let zip = format!("{}.zip", built.strip_suffix(".app").unwrap_or(&built));
    if !options.hosts.is_empty() {
        let pack = Cmd::new([
            "ditto",
            "-c",
            "-k",
            "--sequesterRsrc",
            "--keepParent",
            &built,
            &zip,
        ]);
        if options.dry_run {
            say(format!(
                "this Mac, for the hosts: zip the bundle\n      $ {pack}"
            ));
        } else {
            here.run(&pack)?;
        }
    }

    let machines = std::iter::once((here, Source::Built(built))).chain(
        options
            .hosts
            .iter()
            .map(|host| (Machine::Host(host.clone()), Source::Zip(zip.clone()))),
    );
    let mut failed = Vec::new();
    for (machine, source) in machines {
        if let Err(error) = one_mac(&machine, &source, &choices, options.dry_run) {
            say(format!("{machine}: failed: {error:#}"));
            failed.push(machine.to_string());
        }
    }
    if !failed.is_empty() {
        anyhow::bail!("the try failed on {}", failed.join(", "));
    }
    Ok(())
}

fn one_mac(
    machine: &Machine,
    source: &Source,
    choices: &Choices,
    dry_run: bool,
) -> anyhow::Result<()> {
    let facts = Facts::read(machine)?;
    let steps = install::plan(&facts, source, choices);
    let name = &facts.name;
    if dry_run {
        say(format!("\n{name} ({machine}): {}", facts.summary()));
        say(shown(machine, &steps));
        return Ok(());
    }
    let permissions = install::run(machine, &steps)?;
    say(format!(
        "{name}: Burrow is installed in {INSTALLED} and open; its log is {}/Library/Logs/Burrow/burrow.log",
        facts.home
    ));
    if permissions.is_empty() {
        say(format!(
            "{name}: Burrow did not say which permissions it has; see its log"
        ));
    }
    for permission in permissions {
        say(format!("{name}: {permission}"));
    }
    Ok(())
}

/// The steps as `--dry-run` prints them: each with the commands it would run, and where.
fn shown(machine: &Machine, steps: &[Step]) -> String {
    let mut lines = Vec::new();
    for (number, step) in steps.iter().enumerate() {
        lines.push(format!("  {}. {}", number + 1, step.describe()));
        for run in step.commands(machine) {
            let prompt = if run.here && *machine != Machine::ThisMac {
                "this Mac $"
            } else {
                "$"
            };
            lines.push(format!("      {prompt} {}", run.cmd));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dry_run_shows_each_step_with_its_commands_and_where_they_run() {
        let steps = [
            Step::Upload {
                zip: "/src/target/debug/Burrow.zip".to_owned(),
                folder: "/tmp/try".to_owned(),
            },
            Step::Register,
        ];
        let text = shown(&Machine::Host("studio".to_owned()), &steps);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[0],
            "  1. copy the signed bundle from this Mac and unpack it"
        );
        assert_eq!(
            lines[1],
            "      this Mac $ scp -q -o BatchMode=yes /src/target/debug/Burrow.zip studio:/tmp/try/Burrow.zip"
        );
        assert_eq!(lines[2], "      $ ditto -x -k /tmp/try/Burrow.zip /tmp/try");
        assert_eq!(
            lines[3],
            "  2. register /Applications/Burrow.app with Launch Services"
        );
    }
}
