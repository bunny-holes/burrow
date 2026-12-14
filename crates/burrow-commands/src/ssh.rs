//! The remote port over the user's own `ssh`: `ssh -T -o BatchMode=yes <host> burrow relay`, one request line on its
//! input and one answer line on its output. SSH signs in with the user's config, keys and agent, and checks the host
//! key against their known hosts, as it does in a terminal; it never asks, so a host it does not know yet, or a key
//! that needs a passphrase, ends it with the reason. No private key leaves either computer: only the Burrow keys, which
//! are public, cross.

use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use burrow_app::port::Sink;
use burrow_app::port::commands::Command as BurrowCommand;
use burrow_app::port::remote::{self, Host, Remote};
use burrow_domain::{Cell, ComputerKey};

use crate::wire::{self, Reply};

/// What `burrow relay` is called on the other computer: on its PATH, else where a Mac keeps the app.
const REMOTE_PROGRAMS: [&str; 2] = ["burrow", "/Applications/Burrow.app/Contents/MacOS/burrow"];

/// How long SSH may take to reach the host; it says so itself when it cannot.
const CONNECT_SECONDS: u32 = 10;
/// How long one run may take in all, so a Burrow that does not know `relay` cannot keep it waiting.
const RUN_PATIENCE: Duration = Duration::from_secs(60);

/// How one run of `ssh` ended.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Ran {
    /// Its exit code; none when it was ended by a signal or for taking too long.
    pub status: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Runs `ssh`. The real one runs the user's; tests give their own.
pub trait Runner: Send + Sync {
    /// Runs `ssh` with `arguments`, gives it `input` and waits until it ends. `NotFound` when there is no `ssh`.
    fn run(&self, arguments: &[String], input: &[u8]) -> io::Result<Ran>;
}

/// The remote port: each request runs `ssh` on a thread of its own, so the core never waits.
pub struct SshRemote {
    runner: Arc<dyn Runner>,
    /// The user's SSH config, whose hosts the window offers.
    config: Option<PathBuf>,
}

impl SshRemote {
    pub fn new(runner: Arc<dyn Runner>, config: Option<PathBuf>) -> Self {
        Self { runner, config }
    }

    /// The user's `ssh` and `~/.ssh/config`.
    pub fn system() -> Self {
        let config = std::env::home_dir().map(|home| home.join(".ssh").join("config"));
        Self::new(Arc::new(SystemSsh), config)
    }

    fn reach(
        &self,
        host: &Host,
        command: &BurrowCommand,
        answered: impl FnOnce(Result<Reply, remote::Error>) + Send + 'static,
    ) {
        let runner = Arc::clone(&self.runner);
        let host = host.clone();
        let line = wire::request_line(command);
        let spawned = thread::Builder::new()
            .name("ssh".into())
            .spawn(move || answered(exchange(runner.as_ref(), &host, &line)));
        if let Err(error) = spawned {
            tracing::warn!(%error, "no thread for ssh");
        }
    }
}

impl Remote for SshRemote {
    fn hosts(&mut self) -> Vec<Host> {
        self.config
            .as_ref()
            .and_then(|config| std::fs::read_to_string(config).ok())
            .map_or_default(|text| config_hosts(&text))
    }

    fn fetch_key(&mut self, host: &Host, sink: Sink<remote::Event>) {
        let heard = host.clone();
        self.reach(host, &BurrowCommand::Key, move |reply| {
            let key = reply.and_then(|reply| match reply {
                Reply::Key(line) => ComputerKey::parse(&line)
                    .map_err(|_| remote::Error::Failed("its key could not be read".into())),
                other => Err(unexpected(other)),
            });
            sink.send(remote::Event::KeyHeard { host: heard, key });
        });
    }

    fn introduce(
        &mut self,
        host: &Host,
        key: &ComputerKey,
        at: Option<Cell>,
        replace: bool,
        sink: Sink<remote::Event>,
    ) {
        let heard = host.clone();
        let trust = BurrowCommand::Trust {
            key: key.clone(),
            at,
            replace,
        };
        self.reach(host, &trust, move |reply| {
            let result = reply.and_then(|reply| match reply {
                Reply::Done(_) => Ok(()),
                other => Err(unexpected(other)),
            });
            sink.send(remote::Event::Introduced {
                host: heard,
                result,
            });
        });
    }
}

/// A reply that is not the one asked for, as the error it is.
fn unexpected(reply: Reply) -> remote::Error {
    match reply {
        Reply::Refused(said) => remote::Error::Refused(said),
        Reply::Absent(_) => remote::Error::NotRunning,
        Reply::Key(_) | Reply::Done(_) => {
            remote::Error::Failed("it answered something else".into())
        }
    }
}

/// Sends `line` to the Burrow at `host` and reads its reply, trying each place `burrow` may be there.
pub(crate) fn exchange(
    runner: &dyn Runner,
    host: &Host,
    line: &str,
) -> Result<Reply, remote::Error> {
    for program in REMOTE_PROGRAMS {
        let ran = runner
            .run(&arguments(host, program), line.as_bytes())
            .map_err(|error| match error.kind() {
                io::ErrorKind::NotFound => remote::Error::NoSsh,
                _ => remote::Error::Failed(error.to_string()),
            })?;
        match reply_of(&ran) {
            Err(remote::Error::NoBurrow) => {}
            other => return other,
        }
    }
    Err(remote::Error::NoBurrow)
}

/// `ssh`'s arguments: no terminal, never ask, a time limit on reaching the host, and the host after `--`, so nothing in
/// it is read as an option. The remote command has no part from the user or the other computer.
fn arguments(host: &Host, program: &str) -> Vec<String> {
    [
        "-T",
        "-o",
        "BatchMode=yes",
        "-o",
        &format!("ConnectTimeout={CONNECT_SECONDS}"),
        "--",
        host.as_str(),
        program,
        "relay",
    ]
    .map(str::to_owned)
    .to_vec()
}

/// What one run says: the reply on its output, or why there is none.
fn reply_of(ran: &Ran) -> Result<Reply, remote::Error> {
    let stdout = String::from_utf8_lossy(&ran.stdout);
    if let Some(reply) = stdout.lines().find_map(Reply::read) {
        return Ok(reply);
    }
    let stderr = String::from_utf8_lossy(&ran.stderr);
    let said = last_line(&stderr);
    let no_program = [
        "not recognized",
        "command not found",
        "No such file or directory",
        "not found",
    ]
    .iter()
    .any(|words| stderr.contains(words));
    match ran.status {
        // ssh's own failure: it could not sign in, reach the host or check its key.
        Some(255) => Err(remote::Error::SignIn(
            said.unwrap_or_else(|| "no reason given".into()),
        )),
        // sh and zsh say 127; cmd says 9009; PowerShell says 1 with its words.
        Some(127 | 9009) => Err(remote::Error::NoBurrow),
        _ if no_program => Err(remote::Error::NoBurrow),
        None => Err(remote::Error::Failed("it took too long".into())),
        Some(code) => {
            Err(remote::Error::Failed(said.unwrap_or_else(|| {
                format!("it ended with {code} and no answer")
            })))
        }
    }
}

/// The last line with words in it, at most 200 characters.
fn last_line(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .map(|line| line.chars().take(200).collect())
}

/// The hosts named in an SSH config, in its order, without patterns (`*`, `?`, `!`) or repeats. `Include`d files and
/// `Match` blocks are not read.
pub fn config_hosts(text: &str) -> Vec<Host> {
    let mut hosts: Vec<Host> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let (keyword, rest) = line
            .split_once(|c: char| c.is_whitespace() || c == '=')
            .unwrap_or((line, ""));
        if !keyword.eq_ignore_ascii_case("host") {
            continue;
        }
        for name in rest
            .trim_start_matches(|c: char| c.is_whitespace() || c == '=')
            .split_whitespace()
            .map(|name| name.trim_matches('"'))
        {
            if name.contains(['*', '?', '!']) {
                continue;
            }
            if let Some(host) = Host::from_claim(name)
                && !hosts.contains(&host)
            {
                hosts.push(host);
            }
        }
    }
    hosts
}

/// The user's `ssh`, on their PATH.
pub struct SystemSsh;

impl Runner for SystemSsh {
    fn run(&self, arguments: &[String], input: &[u8]) -> io::Result<Ran> {
        let mut command = Command::new("ssh");
        command
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW: no console flashes up from the window app.
            command.creation_flags(0x0800_0000);
        }
        let mut child = command.spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            // ssh may end before it reads, as when it cannot sign in; what it says then is on stderr.
            let _ = stdin.write_all(input);
        }
        let stdout = child.stdout.take().map(drain);
        let stderr = child.stderr.take().map(drain);
        let deadline = Instant::now() + RUN_PATIENCE;
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status.code();
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            thread::sleep(Duration::from_millis(50));
        };
        Ok(Ran {
            status,
            stdout: stdout.map_or_default(joined),
            stderr: stderr.map_or_default(joined),
        })
    }
}

/// Reads a pipe to its end on a thread, so a full pipe never stops `ssh`.
fn drain(mut pipe: impl Read + Send + 'static) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        bytes
    })
}

fn joined(reader: thread::JoinHandle<Vec<u8>>) -> Vec<u8> {
    reader.join().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(name: &str) -> Host {
        Host::from_claim(name).expect("a test host is valid")
    }

    #[test]
    fn the_hosts_of_a_config_leave_out_patterns_and_repeats() {
        let config = "\
# work
Host able-tei able-tei-wsl
  HostName 100.64.0.2
Host *.lan !bad ?x
host = studio
HOST \"air\"
Match host air
Host able-tei
";
        assert_eq!(
            config_hosts(config),
            [
                host("able-tei"),
                host("able-tei-wsl"),
                host("studio"),
                host("air")
            ]
        );
    }

    #[test]
    fn ssh_is_asked_never_to_ask_and_the_host_cannot_be_an_option() {
        assert_eq!(
            arguments(&host("able-tei"), "burrow").join(" "),
            "-T -o BatchMode=yes -o ConnectTimeout=10 -- able-tei burrow relay"
        );
    }
}
