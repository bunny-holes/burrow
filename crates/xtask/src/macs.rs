//! `cargo xtask mac --install`: the one way to use a build on real Macs. It makes the bundle, which is signed with the
//! team's Developer ID, the only Burrow on this Mac and on each host, opens it, and says per Mac which permissions it
//! has. macOS gives the permissions to the app that asks, so using anything else (the bare program, a second copy)
//! leaves stray entries in System Settings and permissions that seem not to stick.

use std::env;
use std::path::Path;

use crate::install::{self, Choices, Facts, INSTALLED, Source, Step};
use crate::shell::{Cmd, Machine, say, text};

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Options {
    /// Macs beside this one, by the names ssh knows them by.
    pub(crate) hosts: Vec<String>,
    pub(crate) reset_permissions: bool,
    /// Read what is on each Mac, and only print the rest.
    pub(crate) dry_run: bool,
}

/// Installs the signed `bundle` on every Mac.
pub(crate) fn install(bundle: &Path, options: &Options) -> anyhow::Result<()> {
    let built = text(bundle)?.to_owned();
    let here = Machine::ThisComputer;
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
        anyhow::bail!("Burrow could not be installed on {}", failed.join(", "));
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
            let prompt = if run.here && *machine != Machine::ThisComputer {
                "this computer $"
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
                zip: "/src/target/jobs/1/Burrow.zip".to_owned(),
                folder: "/tmp/new".to_owned(),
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
            "      this computer $ scp -q -o BatchMode=yes /src/target/jobs/1/Burrow.zip studio:/tmp/new/Burrow.zip"
        );
        assert_eq!(lines[2], "      $ ditto -x -k /tmp/new/Burrow.zip /tmp/new");
        assert_eq!(
            lines[3],
            "  2. register /Applications/Burrow.app with Launch Services"
        );
    }
}
