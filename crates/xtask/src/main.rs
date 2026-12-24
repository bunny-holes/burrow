//! Burrow's developer commands, `cargo xtask <word>`. `check`, `test`, `verify` and `clean` are in all our repositories
//! and come from `jeopseon-tasks`. The words of Burrow's own are here. None of this is part of the app.
//!
//! What cargo builds stays in `target` for the next command (`builds`). What a command makes of it comes about in a
//! folder of its own (`job`) and replaces the one before only once it is whole. A command installs, publishes or
//! uploads only when asked to.

#![forbid(unsafe_code)]

mod builds;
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

use std::env;
use std::process::ExitCode;

use anyhow::{Context as _, bail};
use jeopseon_tasks::{Error, Tasks};

use crate::builds::Profile;
use crate::job::Job;

/// Burrow's own words: each with what it takes and what it does.
const OWN: [(&str, &str, &str); 6] = [
    (
        "dev",
        "[--release] [--reset-permissions] [--dry-run] | --library",
        "Opens this build of Burrow. On a Mac with the team's Developer ID it is installed first, as `mac --install`
      does, since macOS keeps the permissions only for that app. --library opens only the Library: every part of the UI
      with sample data, without the core.",
    ),
    (
        "desktop",
        "[--release] [--install]",
        "Builds Burrow for this computer into target/. --install puts it in place: on a Mac as `mac` does, on Windows
      with its service, in a terminal opened with Run as administrator.",
    ),
    (
        "mac",
        "[--release] [--install [host...] [--reset-permissions] [--dry-run]]",
        "Builds target/Burrow.app, signed with the team's Developer ID when the keychain has it. --install makes it the
      one Burrow on this Mac and on each host over ssh, sets every other copy aside in ~/BurrowBackup, opens it and says
      which permissions are on. --dry-run builds and signs, then only prints what it would do on each Mac.",
    ),
    (
        "dist",
        "[--tag v2.0.0-next.N]",
        "Makes the files of a preview in target/dist: the ZIP for Apple silicon and sums.txt.",
    ),
    (
        "site",
        "[--deploy]",
        "Checks and builds the homepage, the guides and the draft into target/site. --deploy publishes them.",
    ),
    (
        "compare",
        "",
        "Puts pictures of the app beside the draft's in target/ui-compare, on a Mac.",
    ),
];

#[derive(PartialEq, Eq, Debug)]
enum Task {
    Dev(desktop::Dev),
    Desktop(desktop::Options),
    Mac(desktop::Options),
    Dist { tag: Option<String> },
    Site { deploy: bool },
    Compare,
}

fn main() -> ExitCode {
    let words: Vec<String> = env::args().skip(1).collect();
    let word = words.first().map_or("", String::as_str);
    let ended = if process::is_again() || OWN.iter().any(|(own, ..)| *own == word) {
        tasks().main()
    } else {
        in_a_group(&words).unwrap_or_else(|error| {
            eprintln!("{error:?}");
            ExitCode::FAILURE
        })
    };
    // As a shell says it of a program that a signal ended.
    process::stopped_by().map_or(ended, |signal| {
        ExitCode::from(u8::try_from(128 + signal).unwrap_or(1))
    })
}

/// The words every repository has, and Burrow's own.
fn tasks() -> Tasks {
    let tasks = Tasks::new("Burrow's developer commands.")
        .limit(builds::LIMIT)
        .verified_when_asked(
            "--all",
            "the tests that need an OS or a network, some of which replace the clipboard",
            |tasks| Ok(tasks.test(&["--", "--ignored"])?),
        );
    OWN.into_iter().fold(tasks, |tasks, (name, takes, help)| {
        tasks.task(name, takes, help, move |_, words| {
            // `Tasks` shows an error without what led to it.
            parse(name, words)
                .and_then(|task| perform(&task))
                .map_err(|error| format!("{error:?}").into())
        })
    })
}

/// Runs this program once more, so that a signal ends the cargo it starts too.
fn in_a_group(words: &[String]) -> anyhow::Result<ExitCode> {
    process::listen().context("cannot listen for Ctrl-C")?;
    let mut again = process::again(words)?;
    let status = process::status(&mut again).context("cannot run the task")?;
    let code = status.code().and_then(|code| u8::try_from(code).ok());
    Ok(code.map_or(ExitCode::FAILURE, ExitCode::from))
}

fn perform(task: &Task) -> anyhow::Result<()> {
    process::listen().context("cannot listen for Ctrl-C")?;
    let job = Job::begin()?;
    match task {
        Task::Dev(dev) => desktop::dev(&job, dev),
        Task::Desktop(options) => desktop::desktop(&job, options),
        Task::Mac(options) => desktop::mac(&job, options),
        Task::Dist { tag } => dist::dist(&job, tag.as_deref()),
        Task::Site { deploy } => site::site(&job, *deploy),
        Task::Compare => compare::compare(),
    }
}

/// What the word `name` with the words after it asks for.
fn parse(name: &str, words: &[&str]) -> anyhow::Result<Task> {
    match (name, words) {
        ("dev", ["--library"]) => Ok(Task::Dev(desktop::Dev::Library)),
        ("dev", _) => {
            let app = App::parse(name, words)?;
            if app.install || !app.options.hosts.is_empty() {
                bail!(
                    "cargo xtask dev is for this computer: `cargo xtask mac --install` takes hosts"
                );
            }
            Ok(Task::Dev(desktop::Dev::Burrow {
                profile: app.profile,
                reset_permissions: app.options.reset_permissions,
                dry_run: app.options.dry_run,
            }))
        }
        ("desktop", _) => Ok(Task::Desktop(App::parse(name, words)?.options()?)),
        ("mac", _) => Ok(Task::Mac(App::parse(name, words)?.options()?)),
        ("dist", []) => Ok(Task::Dist { tag: None }),
        ("dist", ["--tag", tag]) => Ok(Task::Dist {
            tag: Some((*tag).to_owned()),
        }),
        ("site", []) => Ok(Task::Site { deploy: false }),
        ("site", ["--deploy"]) => Ok(Task::Site { deploy: true }),
        ("compare", []) => Ok(Task::Compare),
        _ => Err(usage(name)),
    }
}

/// What the word `name` takes, said as the shared ones say it.
fn usage(name: &str) -> anyhow::Error {
    let own = OWN.iter().find(|(own, ..)| *own == name);
    let takes = own.map_or("", |(_, takes, _)| takes);
    Error::Usage(format!("{name} {takes}").trim_end().to_owned()).into()
}

/// What the words that build the app take.
struct App {
    profile: Profile,
    install: bool,
    options: macs::Options,
}

impl App {
    fn parse(name: &str, words: &[&str]) -> anyhow::Result<Self> {
        let mut app = Self {
            profile: Profile::Debug,
            install: false,
            options: macs::Options::default(),
        };
        for &word in words {
            match word {
                "--release" => app.profile = Profile::Release,
                "--install" => app.install = true,
                "--reset-permissions" => app.options.reset_permissions = true,
                "--dry-run" => app.options.dry_run = true,
                flag if flag.starts_with('-') => return Err(usage(name)),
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
        let words: Vec<&str> = line.split_whitespace().collect();
        let (name, words) = words.split_first().context("a line has a word")?;
        parse(name, words)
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
    fn a_word_that_is_not_taken_is_answered_with_those_that_are() {
        for (line, takes) in [
            ("mac --sign", "mac [--release] [--install"),
            ("dev --force", "dev [--release]"),
            ("dist --tag", "dist [--tag"),
            ("site deploy", "site [--deploy]"),
            ("site --help", "site [--deploy]"),
            ("compare now", "compare"),
        ] {
            let error = parsed(line).map_or_else(|error| error.to_string(), |_| String::new());
            let usage = format!("usage: cargo xtask {takes}");
            assert!(error.starts_with(&usage), "{line}: {error}");
        }
    }

    #[test]
    fn every_own_word_does_something() {
        for (name, ..) in OWN {
            assert!(parse(name, &[]).is_ok(), "{name}");
        }
    }
}
