//! One Mac in `cargo xtask mac --install`: what is there ([`Facts`]), what to do about it ([`plan`], a list of
//! [`Step`]s), and doing it ([`run`]).

use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context as _, bail};

use crate::shell::{Cmd, Machine};
use crate::signing::{self, APP_ID};

/// The one place Burrow is installed on every Mac.
pub(crate) const INSTALLED: &str = "/Applications/Burrow.app";

/// Where the copies set aside go, in the home folder of each Mac.
const BACKUP_FOLDER: &str = "BurrowBackup";

/// Launch Services' own tool, which is not on the `PATH`.
const LSREGISTER: &str = "/System/Library/Frameworks/CoreServices.framework/Versions/Current/Frameworks/\
                          LaunchServices.framework/Versions/Current/Support/lsregister";

/// How long Burrow is given to quit (it lets go of the input first), and how often that is looked at.
const QUIT_WAIT: Duration = Duration::from_secs(20);
const QUIT_LOOK: Duration = Duration::from_millis(250);

/// What is on a Mac before anything is done there.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Facts {
    /// The computer's name in System Settings › General › Sharing.
    pub(crate) name: String,
    pub(crate) home: String,
    /// The user's temporary folder, where this installation keeps its files.
    pub(crate) temp: String,
    pub(crate) running: bool,
    pub(crate) installed: Installed,
    /// Every bundle with Burrow's id that Spotlight knows of, the installed one included.
    pub(crate) copies: Vec<String>,
}

/// What is at [`INSTALLED`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Installed {
    Nothing,
    /// A build signed with the team's Developer ID, as this command installs: replaced as it is.
    Signed,
    /// Anything else, such as a preview signed ad hoc: set aside like every other copy.
    Other,
}

impl Facts {
    /// Reads them with commands that change nothing, so `--dry-run` reads them too.
    pub(crate) fn read(machine: &Machine) -> anyhow::Result<Self> {
        let read = |cmd: Cmd| machine.read(&cmd).map(|out| out.trim().to_owned());
        if read(Cmd::new(["uname", "-s"]))? != "Darwin" {
            bail!("{machine} is not a Mac");
        }
        let installed = if !machine.succeeds(&Cmd::new(["test", "-e", INSTALLED]))? {
            Installed::Nothing
        } else if machine.succeeds(&signing::verify(INSTALLED))? {
            Installed::Signed
        } else {
            Installed::Other
        };
        let running = read(count_running())?;
        let copies = read(Cmd::new([
            "mdfind".to_owned(),
            format!("kMDItemCFBundleIdentifier == '{APP_ID}'"),
        ]))?;
        Ok(Self {
            name: read(Cmd::new(["scutil", "--get", "ComputerName"]))?,
            home: read(Cmd::new(["printenv", "HOME"]))?,
            temp: read(Cmd::new(["getconf", "DARWIN_USER_TEMP_DIR"]))?,
            running: running.parse::<u32>().with_context(|| {
                format!("{machine}: `{running}` is not a number of running Burrows")
            })? > 0,
            installed,
            copies: copies
                .lines()
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
                .collect(),
        })
    }

    /// A line on what is there.
    pub(crate) fn summary(&self) -> String {
        let installed = match self.installed {
            Installed::Nothing => "nothing",
            Installed::Signed => "a build signed with the team's Developer ID",
            Installed::Other => "another build",
        };
        let others = self.copies.iter().filter(|copy| *copy != INSTALLED).count();
        format!(
            "Burrow {}; in {INSTALLED}: {installed}; other copies Spotlight knows of: {others}",
            if self.running {
                "is running"
            } else {
                "is not running"
            },
        )
    }
}

/// A JavaScript for Automation program that finds the running Burrows by bundle id through `AppKit`, which also sees
/// them from an ssh session, as `apps`, and then runs `then`; it prints what `then` ends with.
fn with_running(then: &str) -> Cmd {
    Cmd::new([
        "osascript".to_owned(),
        "-l".to_owned(),
        "JavaScript".to_owned(),
        "-e".to_owned(),
        format!(
            "ObjC.import('AppKit'); \
             const apps = $.NSRunningApplication.runningApplicationsWithBundleIdentifier('{APP_ID}'); {then}"
        ),
    ])
}

/// How many Burrows run.
fn count_running() -> Cmd {
    with_running("apps.count")
}

/// Where the signed bundle comes from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Source {
    /// Built on this Mac, at this path in the job's folder.
    Built(String),
    /// Zipped on this Mac, at this path, for a host to copy.
    Zip(String),
}

/// What the person asked for, the same on every Mac.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Choices {
    pub(crate) reset_permissions: bool,
    /// `BURROW_LOG` for the Burrow that is opened, when it was set here.
    pub(crate) log_level: Option<String>,
    /// When this installation began, in the names of the files it makes.
    pub(crate) stamp: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Step {
    /// Makes the folder this installation keeps its files in.
    Stage {
        folder: String,
    },
    /// Copies the zip from this Mac into the folder and unpacks it there.
    Upload {
        zip: String,
        folder: String,
    },
    /// Checks a bundle is signed with the team's Developer ID.
    Verify {
        bundle: String,
    },
    /// Asks every running Burrow to quit, as the Dock's Quit does, and waits until none is left.
    Quit,
    /// Zips a copy into the backup folder, then forgets and removes it.
    SetAside {
        copy: String,
        zip: String,
    },
    /// Tells Launch Services to forget a build left in a `target` folder, which stays where it is.
    Forget {
        copy: String,
    },
    /// Removes the build this command installed before.
    Remove {
        copy: String,
    },
    Install {
        bundle: String,
    },
    /// Tells Launch Services that the installed bundle is Burrow.
    Register,
    /// Forgets what the person allowed, for a clean start.
    ResetPermissions,
    /// Opens the installed Burrow to say which permissions it has.
    CheckPermissions {
        report: String,
    },
    Open {
        log_level: Option<String>,
    },
    CleanUp {
        folder: String,
    },
}

/// What to do on a Mac with `facts` so that only `source`, signed and installed, remains there, and is opened.
pub(crate) fn plan(facts: &Facts, source: &Source, choices: &Choices) -> Vec<Step> {
    let folder = format!(
        "{}/burrow-install-{}",
        facts.temp.trim_end_matches('/'),
        choices.stamp
    );
    let mut steps = vec![Step::Stage {
        folder: folder.clone(),
    }];
    let bundle = match source {
        Source::Built(bundle) => bundle.clone(),
        Source::Zip(zip) => {
            steps.push(Step::Upload {
                zip: zip.clone(),
                folder: folder.clone(),
            });
            format!("{folder}/Burrow.app")
        }
    };
    // Before anything is quit or removed, so a bad copy leaves the Mac as it was.
    steps.push(Step::Verify {
        bundle: bundle.clone(),
    });
    if facts.running {
        steps.push(Step::Quit);
    }
    for copy in facts
        .copies
        .iter()
        .filter(|copy| **copy != INSTALLED && **copy != bundle)
    {
        steps.push(if in_target_folder(copy) {
            Step::Forget { copy: copy.clone() }
        } else {
            set_aside(facts, copy, &choices.stamp)
        });
    }
    match facts.installed {
        Installed::Nothing => {}
        Installed::Signed => steps.push(Step::Remove {
            copy: INSTALLED.to_owned(),
        }),
        Installed::Other => steps.push(set_aside(facts, INSTALLED, &choices.stamp)),
    }
    steps.extend([
        Step::Install { bundle },
        Step::Verify {
            bundle: INSTALLED.to_owned(),
        },
        Step::Register,
    ]);
    if choices.reset_permissions {
        steps.push(Step::ResetPermissions);
    }
    steps.extend([
        Step::CheckPermissions {
            report: format!("{folder}/permissions.txt"),
        },
        Step::Open {
            log_level: choices.log_level.clone(),
        },
        Step::CleanUp { folder },
    ]);
    steps
}

/// A build cargo left under a `target` folder: it stays, and is made again by the next build.
fn in_target_folder(copy: &str) -> bool {
    copy.split('/').any(|part| part == "target")
}

/// The zip a copy is set aside in, named after where it was so two copies never share one.
fn set_aside(facts: &Facts, copy: &str, stamp: &str) -> Step {
    let name = copy.trim_start_matches('/').replace('/', "-");
    Step::SetAside {
        copy: copy.to_owned(),
        zip: format!("{}/{BACKUP_FOLDER}/{name}-{stamp}.zip", facts.home),
    }
}

/// A command of a step, and where it runs: on the Mac the step is for, or on this Mac.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Run {
    pub(crate) here: bool,
    pub(crate) cmd: Cmd,
}

impl Run {
    fn there<S: Into<String>>(words: impl IntoIterator<Item = S>) -> Self {
        Self {
            here: false,
            cmd: Cmd::new(words),
        }
    }
}

impl Step {
    /// What the step does, in a line.
    pub(crate) fn describe(&self) -> String {
        match self {
            Self::Stage { folder } => format!("make {folder} for this installation"),
            Self::Upload { .. } => "copy the signed bundle from this Mac and unpack it".to_owned(),
            Self::Verify { bundle } => {
                format!("check {bundle} is signed with the team's Developer ID")
            }
            Self::Quit => "quit Burrow, which lets go of the mouse and keyboard first".to_owned(),
            Self::SetAside { copy, zip } => format!("set {copy} aside in {zip}, then remove it"),
            Self::Forget { copy } => {
                format!("make Launch Services forget {copy}, a build that stays where it is")
            }
            Self::Remove { copy } => format!("remove {copy}, which this command installed before"),
            Self::Install { bundle } => format!("install {bundle} as {INSTALLED}"),
            Self::Register => format!("register {INSTALLED} with Launch Services"),
            Self::ResetPermissions => {
                "reset Accessibility and Input Monitoring for Burrow".to_owned()
            }
            Self::CheckPermissions { .. } => {
                "ask the installed Burrow which permissions it has".to_owned()
            }
            Self::Open { .. } => {
                format!("open {INSTALLED}; it logs to ~/Library/Logs/Burrow/burrow.log")
            }
            Self::CleanUp { folder } => format!("remove {folder}"),
        }
    }

    /// The commands it runs on `machine`, in order.
    pub(crate) fn commands(&self, machine: &Machine) -> Vec<Run> {
        match self {
            Self::Stage { folder } => vec![Run::there(["mkdir", "-p", folder])],
            Self::Upload { zip, folder } => vec![
                Run {
                    here: true,
                    cmd: Cmd::new([
                        "scp".to_owned(),
                        "-q".to_owned(),
                        "-o".to_owned(),
                        "BatchMode=yes".to_owned(),
                        zip.clone(),
                        format!("{machine}:{folder}/Burrow.zip"),
                    ]),
                },
                Run::there([
                    "ditto".to_owned(),
                    "-x".to_owned(),
                    "-k".to_owned(),
                    format!("{folder}/Burrow.zip"),
                    folder.clone(),
                ]),
            ],
            Self::Verify { bundle } => vec![Run {
                here: false,
                cmd: signing::verify(bundle),
            }],
            Self::Quit => vec![Run {
                here: false,
                // `terminate` is the Dock's Quit; a method with no arguments runs when it is read.
                cmd: with_running(
                    "for (let i = 0; i < apps.count; i++) apps.objectAtIndex(i).terminate; apps.count",
                ),
            }],
            Self::SetAside { copy, zip } => {
                let folder = Path::new(zip)
                    .parent()
                    .and_then(Path::to_str)
                    .unwrap_or(".");
                vec![
                    Run::there(["mkdir", "-p", folder]),
                    Run::there([
                        "ditto",
                        "-c",
                        "-k",
                        "--sequesterRsrc",
                        "--keepParent",
                        copy,
                        zip,
                    ]),
                    Run::there([LSREGISTER, "-u", copy]),
                    Run::there(["rm", "-rf", copy]),
                ]
            }
            Self::Forget { copy } => vec![Run::there([LSREGISTER, "-u", copy])],
            Self::Remove { copy } => vec![Run::there(["rm", "-rf", copy])],
            Self::Install { bundle } => vec![Run::there(["ditto", bundle, INSTALLED])],
            Self::Register => vec![Run::there([LSREGISTER, "-f", INSTALLED])],
            Self::ResetPermissions => vec![
                Run::there(["tccutil", "reset", "Accessibility", APP_ID]),
                Run::there(["tccutil", "reset", "ListenEvent", APP_ID]),
            ],
            // Opened with `open`, so that macOS answers for Burrow and not for ssh or the terminal; `-n` for a second
            // one beside any that runs, `-W` to wait for its answer.
            Self::CheckPermissions { report } => vec![
                Run::there([
                    "open",
                    "-n",
                    "-W",
                    "--stdout",
                    report,
                    "--stderr",
                    "/dev/null",
                    INSTALLED,
                    "--args",
                    "--check-permissions",
                ]),
                Run::there(["cat", report]),
            ],
            // `open`, so that launchd starts it and macOS asks for the permissions on Burrow's behalf.
            Self::Open { log_level } => {
                let mut open = vec!["open".to_owned()];
                if let Some(level) = log_level {
                    open.extend(["--env".to_owned(), format!("BURROW_LOG={level}")]);
                }
                open.push(INSTALLED.to_owned());
                vec![Run::there(open)]
            }
            Self::CleanUp { folder } => vec![Run::there(["rm", "-rf", folder])],
        }
    }
}

/// Takes the steps on `machine` and gives what the installed Burrow said about its permissions.
pub(crate) fn run(machine: &Machine, steps: &[Step]) -> anyhow::Result<Vec<String>> {
    let mut permissions = Vec::new();
    for step in steps {
        eprintln!("{machine}: {}", step.describe());
        let runs = step.commands(machine);
        let Some((last, first)) = runs.split_last() else {
            continue;
        };
        for run in first {
            on(machine, run).run(&run.cmd)?;
        }
        match step {
            // The last command reads what Burrow wrote.
            Step::CheckPermissions { .. } => {
                permissions = on(machine, last)
                    .read(&last.cmd)?
                    .lines()
                    .map(str::to_owned)
                    .collect();
            }
            Step::Quit => {
                on(machine, last).run(&last.cmd)?;
                wait_until_quit(machine)?;
            }
            // Spotlight still finds a build Launch Services was made to forget before, and `lsregister -u` fails on one
            // it does not know: forgotten already, so the installation goes on.
            Step::Forget { copy } => {
                if on(machine, last).run(&last.cmd).is_err() {
                    eprintln!("{machine}: Launch Services did not know {copy}: forgotten already");
                }
            }
            _ => on(machine, last).run(&last.cmd)?,
        }
    }
    Ok(permissions)
}

fn on<'a>(machine: &'a Machine, run: &Run) -> &'a Machine {
    if run.here {
        &Machine::ThisComputer
    } else {
        machine
    }
}

fn wait_until_quit(machine: &Machine) -> anyhow::Result<()> {
    let began = Instant::now();
    let count = count_running();
    while machine.read(&count)?.trim() != "0" {
        if began.elapsed() > QUIT_WAIT {
            bail!(
                "{machine}: Burrow did not quit within {} seconds: quit it there and try again",
                QUIT_WAIT.as_secs()
            );
        }
        thread::sleep(QUIT_LOOK);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAMP: &str = "20261213T120000Z";

    fn facts(running: bool, installed: Installed, copies: &[&str]) -> Facts {
        Facts {
            name: "Studio".to_owned(),
            home: "/Users/b".to_owned(),
            temp: "/var/folders/x/T/".to_owned(),
            running,
            installed,
            copies: copies.iter().map(|copy| (*copy).to_owned()).collect(),
        }
    }

    fn choices(reset_permissions: bool) -> Choices {
        Choices {
            reset_permissions,
            log_level: None,
            stamp: STAMP.to_owned(),
        }
    }

    const FOLDER: &str = "/var/folders/x/T/burrow-install-20261213T120000Z";

    /// The steps every plan ends with, after the installed copy is taken care of.
    fn install_and_open(bundle: &str) -> Vec<Step> {
        vec![
            Step::Install {
                bundle: bundle.to_owned(),
            },
            Step::Verify {
                bundle: INSTALLED.to_owned(),
            },
            Step::Register,
            Step::CheckPermissions {
                report: format!("{FOLDER}/permissions.txt"),
            },
            Step::Open { log_level: None },
            Step::CleanUp {
                folder: FOLDER.to_owned(),
            },
        ]
    }

    #[test]
    fn a_host_gets_the_zip_checks_it_quits_burrow_and_sets_every_other_copy_aside() {
        let found = facts(
            true,
            Installed::Other,
            &[
                "/Users/b/Applications/Burrow.app",
                INSTALLED,
                "/Users/b/BurrowBackup/Burrow-Applications-2.0.0.app",
                "/Users/b/src/burrow/target/release/Burrow.app",
            ],
        );
        let source = Source::Zip("/src/burrow/target/jobs/1/Burrow.zip".to_owned());
        let mut expected = vec![
            Step::Stage {
                folder: FOLDER.to_owned(),
            },
            Step::Upload {
                zip: "/src/burrow/target/jobs/1/Burrow.zip".to_owned(),
                folder: FOLDER.to_owned(),
            },
            Step::Verify {
                bundle: format!("{FOLDER}/Burrow.app"),
            },
            Step::Quit,
            Step::SetAside {
                copy: "/Users/b/Applications/Burrow.app".to_owned(),
                zip: format!("/Users/b/BurrowBackup/Users-b-Applications-Burrow.app-{STAMP}.zip"),
            },
            Step::SetAside {
                copy: "/Users/b/BurrowBackup/Burrow-Applications-2.0.0.app".to_owned(),
                zip: format!(
                    "/Users/b/BurrowBackup/Users-b-BurrowBackup-Burrow-Applications-2.0.0.app-{STAMP}.zip"
                ),
            },
            Step::Forget {
                copy: "/Users/b/src/burrow/target/release/Burrow.app".to_owned(),
            },
            Step::SetAside {
                copy: INSTALLED.to_owned(),
                zip: format!("/Users/b/BurrowBackup/Applications-Burrow.app-{STAMP}.zip"),
            },
        ];
        expected.extend(install_and_open(&format!("{FOLDER}/Burrow.app")));
        assert_eq!(plan(&found, &source, &choices(false)), expected);
    }

    #[test]
    fn this_mac_replaces_the_build_installed_before_and_leaves_the_new_one_alone() {
        let built = "/src/burrow/target/jobs/1/Burrow.app";
        let found = facts(false, Installed::Signed, &[INSTALLED, built]);
        let mut expected = vec![
            Step::Stage {
                folder: FOLDER.to_owned(),
            },
            Step::Verify {
                bundle: built.to_owned(),
            },
            Step::Remove {
                copy: INSTALLED.to_owned(),
            },
        ];
        expected.extend(install_and_open(built));
        assert_eq!(
            plan(&found, &Source::Built(built.to_owned()), &choices(false)),
            expected
        );
    }

    #[test]
    fn resetting_the_permissions_comes_before_asking_for_them() {
        let built = "/src/burrow/target/jobs/1/Burrow.app";
        let steps = plan(
            &facts(false, Installed::Nothing, &[]),
            &Source::Built(built.to_owned()),
            &choices(true),
        );
        let reset = steps
            .iter()
            .position(|step| *step == Step::ResetPermissions);
        let check = steps
            .iter()
            .position(|step| matches!(step, Step::CheckPermissions { .. }));
        assert!(reset.is_some() && reset < check);
        assert!(
            !steps
                .iter()
                .any(|step| matches!(step, Step::Remove { .. } | Step::SetAside { .. }))
        );
    }

    #[test]
    fn only_a_folder_named_target_holds_builds() {
        assert!(in_target_folder(
            "/Users/b/orca/workspaces/burrow/x/target/release/Burrow.app"
        ));
        assert!(!in_target_folder("/Users/b/targets/Burrow.app"));
        assert!(!in_target_folder("/Applications/Burrow.app"));
    }

    fn lines(step: &Step, machine: &Machine) -> Vec<String> {
        step.commands(machine)
            .iter()
            .map(|run| format!("{}{}", if run.here { "here: " } else { "" }, run.cmd))
            .collect()
    }

    #[test]
    fn a_host_copies_the_zip_from_here() {
        let host = Machine::Host("studio".to_owned());
        let upload = Step::Upload {
            zip: "/src/burrow/target/jobs/1/Burrow.zip".to_owned(),
            folder: FOLDER.to_owned(),
        };
        assert_eq!(
            lines(&upload, &host),
            [
                format!(
                    "here: scp -q -o BatchMode=yes /src/burrow/target/jobs/1/Burrow.zip studio:{FOLDER}/Burrow.zip"
                ),
                format!("ditto -x -k {FOLDER}/Burrow.zip {FOLDER}"),
            ]
        );
    }

    #[test]
    fn a_copy_set_aside_is_zipped_before_it_is_removed() {
        let step = Step::SetAside {
            copy: "/Users/b/Applications/Burrow.app".to_owned(),
            zip: "/Users/b/BurrowBackup/a.zip".to_owned(),
        };
        assert_eq!(
            lines(&step, &Machine::ThisComputer),
            [
                "mkdir -p /Users/b/BurrowBackup".to_owned(),
                "ditto -c -k --sequesterRsrc --keepParent /Users/b/Applications/Burrow.app /Users/b/BurrowBackup/a.zip"
                    .to_owned(),
                format!("{LSREGISTER} -u /Users/b/Applications/Burrow.app"),
                "rm -rf /Users/b/Applications/Burrow.app".to_owned(),
            ]
        );
    }

    #[test]
    fn burrow_is_opened_through_launch_services() {
        let report = format!("{FOLDER}/permissions.txt");
        let check = Step::CheckPermissions {
            report: report.clone(),
        };
        assert_eq!(
            lines(&check, &Machine::ThisComputer),
            [
                format!(
                    "open -n -W --stdout {report} --stderr /dev/null {INSTALLED} --args --check-permissions"
                ),
                format!("cat {report}"),
            ]
        );
        let open = Step::Open {
            log_level: Some("burrow_net=debug,info".to_owned()),
        };
        assert_eq!(
            lines(&open, &Machine::ThisComputer),
            [format!(
                "open --env BURROW_LOG=burrow_net=debug,info {INSTALLED}"
            )]
        );
    }

    #[test]
    fn burrow_is_asked_to_quit_by_its_bundle_id() {
        assert_eq!(
            lines(&Step::Quit, &Machine::ThisComputer),
            [
                r"osascript -l JavaScript -e 'ObjC.import('\''AppKit'\''); const apps = $.NSRunningApplication.runningApplicationsWithBundleIdentifier('\''io.github.bunny-holes.burrow'\''); for (let i = 0; i < apps.count; i++) apps.objectAtIndex(i).terminate; apps.count'"
            ]
        );
    }

    #[test]
    fn the_permissions_are_reset_for_burrow_only() {
        assert_eq!(
            lines(&Step::ResetPermissions, &Machine::ThisComputer),
            [
                "tccutil reset Accessibility io.github.bunny-holes.burrow",
                "tccutil reset ListenEvent io.github.bunny-holes.burrow",
            ]
        );
    }
}
