//! Burrow's developer commands: every task goes through cargo, as `cargo dev` or `cargo verify` (the aliases are in
//! `.cargo/config.toml`), and its steps are here. None of this is part of the app.
//!
//! A command builds in a folder of its own and removes it at the end (`job`), and what it made replaces the one before
//! only once it is whole. It installs, publishes or uploads only when asked to.

#![forbid(unsafe_code)]

mod bundle;
mod compare;
mod desktop;
mod dist;
mod install;
mod job;
mod macs;
mod process;
mod shell;
mod signing;
mod site;
mod verify;

use std::env;
use std::path::Path;
use std::process::ExitCode;

use anyhow::{Context as _, bail};

use crate::job::{Job, Profile};

const USAGE: &str = "usage:
  cargo dev [--release] [--reset-permissions] [--dry-run]
      Opens this build of Burrow. On a Mac with the team's Developer ID it is installed first, as `cargo mac --install`
      does, since macOS keeps the permissions only for that app.
  cargo dev --library
      Opens only the Library: every part of the UI with sample data, without the core.
  cargo desktop [--release] [--install]
      Builds Burrow for this computer into target/. --install puts it in place: on a Mac as `cargo mac` does, on
      Windows with its service, in a terminal opened with Run as administrator.
  cargo mac [--release] [--install [host...] [--reset-permissions] [--dry-run]]
      Builds target/Burrow.app, signed with the team's Developer ID when the keychain has it. --install makes it the one
      Burrow on this Mac and on each host over ssh, sets every other copy aside in ~/BurrowBackup, opens it and says
      which permissions are on. --dry-run builds and signs, then only prints what it would do on each Mac.
  cargo verify [-p crate]... [--all]
      The one check: rustfmt, cargo-deny, Clippy and the tests. -p keeps Clippy and the tests to these crates. --all also
      runs the tests that need an OS or a network, some of which replace the clipboard.
  cargo dist [--tag v2.0.0-next.N]
      Makes the files of a preview in target/dist: the ZIP for Apple silicon and sums.txt.
  cargo site [--deploy]
      Checks and builds the homepage, the guides and the draft into target/site. --deploy publishes them.
  cargo compare
      Puts pictures of the app beside the draft's in target/ui-compare, on a Mac.

Each builds in a folder of its own under target/jobs and removes it at the end. With CARGO_TARGET_DIR set it builds there
and leaves it, for checks in quick succession.";

#[derive(PartialEq, Eq, Debug)]
enum Task {
    Help,
    Dev(desktop::Dev),
    Desktop(desktop::Options),
    Mac(desktop::Options),
    Verify(verify::Options),
    Dist { tag: Option<String> },
    Site { deploy: bool },
    Compare,
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let Err(error) = parse(&args).and_then(|task| perform(&task)) else {
        return ExitCode::SUCCESS;
    };
    eprintln!("Error: {error:?}");
    // As a shell says it of a program that a signal ended.
    let code = process::stopped_by().map_or(1, |signal| 128 + signal);
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}

fn perform(task: &Task) -> anyhow::Result<()> {
    if *task == Task::Help {
        shell::say(USAGE);
        return Ok(());
    }
    // The commands name paths from the repository root, wherever cargo was run.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    env::set_current_dir(&root).with_context(|| format!("cannot enter {}", root.display()))?;
    process::listen().context("cannot listen for Ctrl-C")?;
    let job = Job::begin()?;
    match task {
        Task::Help => Ok(()),
        Task::Dev(dev) => desktop::dev(&job, dev),
        Task::Desktop(options) => desktop::desktop(&job, options),
        Task::Mac(options) => desktop::mac(&job, options),
        Task::Verify(options) => verify::verify(&job, options),
        Task::Dist { tag } => dist::dist(&job, tag.as_deref()),
        Task::Site { deploy } => site::site(&job, *deploy),
        Task::Compare => compare::compare(&job),
    }
}

fn parse(args: &[&str]) -> anyhow::Result<Task> {
    let Some((&name, rest)) = args.split_first() else {
        return Ok(Task::Help);
    };
    if ["help", "--help", "-h"].contains(&name)
        || rest.iter().any(|arg| ["--help", "-h"].contains(arg))
    {
        return Ok(Task::Help);
    }
    match (name, rest) {
        ("dev", ["--library"]) => Ok(Task::Dev(desktop::Dev::Library)),
        ("dev", _) => {
            let app = App::parse(name, rest)?;
            if app.install || !app.options.hosts.is_empty() {
                bail!("cargo dev is for this computer: `cargo mac --install` takes hosts");
            }
            Ok(Task::Dev(desktop::Dev::Burrow {
                profile: app.profile,
                reset_permissions: app.options.reset_permissions,
                dry_run: app.options.dry_run,
            }))
        }
        ("desktop", _) => Ok(Task::Desktop(App::parse(name, rest)?.options()?)),
        ("mac", _) => Ok(Task::Mac(App::parse(name, rest)?.options()?)),
        ("verify", _) => {
            let mut options = verify::Options::default();
            let mut rest = rest.iter();
            while let Some(&arg) = rest.next() {
                match arg {
                    "--all" => options.all = true,
                    "-p" => match rest.next() {
                        Some(&package) => options.crates.push(package.to_owned()),
                        None => bail!("-p needs the name of a crate"),
                    },
                    _ => return Err(not_taken(name, arg)),
                }
            }
            Ok(Task::Verify(options))
        }
        ("dist", []) => Ok(Task::Dist { tag: None }),
        ("dist", ["--tag", tag]) => Ok(Task::Dist {
            tag: Some((*tag).to_owned()),
        }),
        ("site", []) => Ok(Task::Site { deploy: false }),
        ("site", ["--deploy"]) => Ok(Task::Site { deploy: true }),
        ("compare", []) => Ok(Task::Compare),
        ("dist" | "site" | "compare", _) => Err(not_taken(name, &rest.join(" "))),
        _ => bail!("there is no cargo {name}\n{USAGE}"),
    }
}

fn not_taken(name: &str, arg: &str) -> anyhow::Error {
    anyhow::anyhow!("cargo {name} does not take {arg}\n{USAGE}")
}

/// What the commands that build the app take.
struct App {
    profile: Profile,
    install: bool,
    options: macs::Options,
}

impl App {
    fn parse(name: &str, args: &[&str]) -> anyhow::Result<Self> {
        let mut app = Self {
            profile: Profile::Debug,
            install: false,
            options: macs::Options::default(),
        };
        for &arg in args {
            match arg {
                "--release" => app.profile = Profile::Release,
                "--install" => app.install = true,
                "--reset-permissions" => app.options.reset_permissions = true,
                "--dry-run" => app.options.dry_run = true,
                flag if flag.starts_with('-') => return Err(not_taken(name, flag)),
                host => app.options.hosts.push(host.to_owned()),
            }
        }
        Ok(app)
    }

    fn options(self) -> anyhow::Result<desktop::Options> {
        if !self.install && self.options != macs::Options::default() {
            bail!("hosts, --reset-permissions and --dry-run go with --install");
        }
        Ok(desktop::Options {
            profile: self.profile,
            install: self.install.then_some(self.options),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(line: &str) -> anyhow::Result<Task> {
        parse(&line.split_whitespace().collect::<Vec<_>>())
    }

    #[test]
    fn the_app_is_left_in_target_unless_it_is_to_be_installed() -> anyhow::Result<()> {
        assert_eq!(
            parsed("mac --release")?,
            Task::Mac(desktop::Options {
                profile: Profile::Release,
                install: None,
            })
        );
        assert_eq!(
            parsed("desktop --install")?,
            Task::Desktop(desktop::Options {
                profile: Profile::Debug,
                install: Some(macs::Options::default()),
            })
        );
        for without in ["mac studio", "mac --dry-run", "desktop --reset-permissions"] {
            assert!(parsed(without).is_err(), "{without} does not install");
        }
        Ok(())
    }

    #[test]
    fn an_installation_takes_flags_and_hosts_in_any_order() -> anyhow::Result<()> {
        assert_eq!(
            parsed("mac studio --dry-run --install laptop --reset-permissions")?,
            Task::Mac(desktop::Options {
                profile: Profile::Debug,
                install: Some(macs::Options {
                    hosts: vec!["studio".to_owned(), "laptop".to_owned()],
                    reset_permissions: true,
                    dry_run: true,
                }),
            })
        );
        Ok(())
    }

    #[test]
    fn dev_opens_burrow_or_the_library_on_this_computer() -> anyhow::Result<()> {
        assert_eq!(
            parsed("dev --dry-run")?,
            Task::Dev(desktop::Dev::Burrow {
                profile: Profile::Debug,
                reset_permissions: false,
                dry_run: true,
            })
        );
        assert_eq!(parsed("dev --library")?, Task::Dev(desktop::Dev::Library));
        // The Library is only in debug builds.
        assert!(parsed("dev --library --release").is_err());
        assert!(parsed("dev studio").is_err());
        Ok(())
    }

    #[test]
    fn the_check_takes_crates_and_all_tests() -> anyhow::Result<()> {
        assert_eq!(
            parsed("verify -p burrow-net --all -p burrow")?,
            Task::Verify(verify::Options {
                crates: vec!["burrow-net".to_owned(), "burrow".to_owned()],
                all: true,
            })
        );
        assert!(parsed("verify -p").is_err());
        Ok(())
    }

    #[test]
    fn publishing_is_asked_for() -> anyhow::Result<()> {
        assert_eq!(parsed("site")?, Task::Site { deploy: false });
        assert_eq!(parsed("site --deploy")?, Task::Site { deploy: true });
        assert_eq!(parsed("dist")?, Task::Dist { tag: None });
        assert_eq!(
            parsed("dist --tag v2.0.0-next.1")?,
            Task::Dist {
                tag: Some("v2.0.0-next.1".to_owned())
            }
        );
        Ok(())
    }

    #[test]
    fn what_a_command_does_not_take_is_refused_and_help_is_given() -> anyhow::Result<()> {
        for wrong in [
            "mac --sign",
            "dev --force",
            "verify now",
            "dist --tag",
            "site deploy",
            "check",
        ] {
            assert!(parsed(wrong).is_err(), "{wrong}");
        }
        for asking in ["", "help", "--help", "mac --help", "verify -p burrow -h"] {
            assert_eq!(parsed(asking)?, Task::Help, "{asking}");
        }
        Ok(())
    }
}
