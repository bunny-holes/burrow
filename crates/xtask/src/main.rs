//! Burrow's developer commands, run as `cargo xtask <command>` (the alias is in `.cargo/config.toml`). They build and
//! check the app; none of this is part of it.

#![forbid(unsafe_code)]

mod bundle;
mod check;
mod install;
mod shell;
mod signing;
mod try_macs;

use std::env;
use std::path::Path;

use anyhow::{Context as _, bail};

use crate::bundle::{Profile, Signing};

const USAGE: &str = "usage:
  cargo xtask bundle [--release] [--ad-hoc]
      Builds target/<profile>/Burrow.app, signed with the team's Developer ID (or ad hoc, for the preview workflow),
      and prints its path.
  cargo xtask try [--release] [--reset-permissions] [--dry-run] [host...]
      Installs that one signed Burrow.app on this Mac and on each host over ssh, sets every other copy aside in
      ~/BurrowBackup, opens it and says which permissions are on. --dry-run builds and signs, then only prints what
      it would do on each Mac.
  cargo xtask check
      The one check: rustfmt, Clippy, the tests and cargo-deny.";

#[derive(PartialEq, Eq, Debug)]
enum Task {
    Bundle(bundle::Options),
    Try(try_macs::Options),
    Check,
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let task = parse(&args)?;
    // The commands name paths from the repository root, wherever cargo was run.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    env::set_current_dir(&root).with_context(|| format!("cannot enter {}", root.display()))?;
    match task {
        Task::Bundle(options) => {
            let bundle = bundle::bundle(options)?;
            shell::say(bundle.display());
            Ok(())
        }
        Task::Try(options) => try_macs::try_macs(&options),
        Task::Check => check::check(),
    }
}

fn parse(args: &[String]) -> anyhow::Result<Task> {
    let Some((task, rest)) = args.split_first() else {
        bail!("{USAGE}");
    };
    let rest = rest.iter().map(String::as_str);
    match task.as_str() {
        "bundle" => {
            let mut options = bundle::Options {
                profile: Profile::Debug,
                signing: Signing::Team,
            };
            for arg in rest {
                match arg {
                    "--release" => options.profile = Profile::Release,
                    "--ad-hoc" => options.signing = Signing::AdHoc,
                    other => bail!("cargo xtask bundle does not take {other}\n{USAGE}"),
                }
            }
            Ok(Task::Bundle(options))
        }
        "try" => {
            let mut options = try_macs::Options {
                profile: Profile::Debug,
                reset_permissions: false,
                dry_run: false,
                hosts: Vec::new(),
            };
            for arg in rest {
                match arg {
                    "--release" => options.profile = Profile::Release,
                    "--reset-permissions" => options.reset_permissions = true,
                    "--dry-run" => options.dry_run = true,
                    flag if flag.starts_with('-') => {
                        bail!("cargo xtask try does not take {flag}\n{USAGE}")
                    }
                    host => options.hosts.push(host.to_owned()),
                }
            }
            Ok(Task::Try(options))
        }
        "check" if args.len() == 1 => Ok(Task::Check),
        _ => bail!("{USAGE}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(line: &str) -> anyhow::Result<Task> {
        let args: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        parse(&args)
    }

    #[test]
    fn bundle_signs_with_the_team_unless_asked_for_ad_hoc() -> anyhow::Result<()> {
        assert_eq!(
            parsed("bundle")?,
            Task::Bundle(bundle::Options {
                profile: Profile::Debug,
                signing: Signing::Team
            })
        );
        assert_eq!(
            parsed("bundle --ad-hoc --release")?,
            Task::Bundle(bundle::Options {
                profile: Profile::Release,
                signing: Signing::AdHoc
            })
        );
        Ok(())
    }

    #[test]
    fn try_takes_flags_and_hosts_in_any_order() -> anyhow::Result<()> {
        assert_eq!(
            parsed("try studio --dry-run laptop --reset-permissions")?,
            Task::Try(try_macs::Options {
                profile: Profile::Debug,
                reset_permissions: true,
                dry_run: true,
                hosts: vec!["studio".to_owned(), "laptop".to_owned()],
            })
        );
        Ok(())
    }

    #[test]
    fn what_a_task_does_not_take_is_refused() {
        assert!(parsed("").is_err());
        assert!(parsed("bundle --sign").is_err());
        assert!(parsed("try --force").is_err());
        assert!(parsed("check now").is_err());
        assert!(parsed("install").is_err());
    }
}
