//! Programs run on this computer, or over ssh on another Mac, and how they read when printed.

use std::borrow::Cow;
use std::fmt;
use std::io::{self, Write as _};
use std::path::Path;
use std::process::{Command, Output, Stdio};

use anyhow::{Context as _, bail};

use crate::process;

/// What the commands tell: on stdout, where `cargo xtask mac` leaves only the path of the app. The programs they run
/// write to stderr.
pub(crate) fn say(line: impl fmt::Display) {
    // Nothing is left to tell when stdout is gone.
    let _ = writeln!(io::stdout().lock(), "{line}");
}

/// A program and its arguments: run as they are on this computer, and as one line for the shell of another.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Cmd {
    words: Vec<String>,
}

impl Cmd {
    pub(crate) fn new<S: Into<String>>(words: impl IntoIterator<Item = S>) -> Self {
        Self {
            words: words.into_iter().map(Into::into).collect(),
        }
    }
}

impl fmt::Display for Cmd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words: Vec<Cow<'_, str>> = self.words.iter().map(|word| quote(word)).collect();
        f.write_str(&words.join(" "))
    }
}

/// `word` as a POSIX shell, zsh included, reads it back: as it is when it holds nothing a shell treats specially, in
/// single quotes otherwise. zsh expands a word that starts with `=`.
fn quote(word: &str) -> Cow<'_, str> {
    let plain = !word.is_empty()
        && !word.starts_with('=')
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:,@%+=".contains(c));
    if plain {
        Cow::Borrowed(word)
    } else {
        Cow::Owned(format!("'{}'", word.replace('\'', r"'\''")))
    }
}

/// `path` as a word of a command.
pub(crate) fn text(path: &Path) -> anyhow::Result<&str> {
    path.to_str()
        .with_context(|| format!("{} is not UTF-8", path.display()))
}

/// Where a command runs.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Machine {
    ThisComputer,
    /// Another Mac, by the name ssh knows it by. Its login shell runs the command line.
    Host(String),
}

/// What ssh exits with when it could not run the command at all.
const SSH_FAILED: i32 = 255;

impl Machine {
    /// Runs `cmd`. What it writes goes to stderr; it fails when the command fails.
    pub(crate) fn run(&self, cmd: &Cmd) -> anyhow::Result<()> {
        let status = process::status(self.command(cmd).stdout(Stdio::from(io::stderr())))
            .with_context(|| format!("{self}: cannot run {cmd}"))?;
        if !status.success() {
            bail!("{self}: `{cmd}` failed ({status})");
        }
        Ok(())
    }

    /// Runs `cmd` and gives what it wrote to stdout; it fails when the command fails.
    pub(crate) fn read(&self, cmd: &Cmd) -> anyhow::Result<String> {
        let output = self.output(cmd)?;
        if !output.status.success() {
            bail!(
                "{self}: `{cmd}` failed ({}): {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        String::from_utf8(output.stdout).with_context(|| format!("{self}: `{cmd}` wrote no text"))
    }

    /// Runs `cmd` and gives what it wrote to stdout and stderr, whether it failed or not.
    pub(crate) fn output(&self, cmd: &Cmd) -> anyhow::Result<Output> {
        let output = process::output(&mut self.command(cmd))
            .with_context(|| format!("{self}: cannot run {cmd}"))?;
        self.reached(output.status.code())?;
        Ok(output)
    }

    /// Whether `cmd` succeeds; what it writes is dropped.
    pub(crate) fn succeeds(&self, cmd: &Cmd) -> anyhow::Result<bool> {
        let mut command = self.command(cmd);
        let status = process::status(command.stdout(Stdio::null()).stderr(Stdio::null()))
            .with_context(|| format!("{self}: cannot run {cmd}"))?;
        self.reached(status.code())?;
        Ok(status.success())
    }

    /// A command that failed on another Mac may not have run there at all: ssh says so with its own exit code.
    fn reached(&self, code: Option<i32>) -> anyhow::Result<()> {
        if matches!(self, Self::Host(_)) && code == Some(SSH_FAILED) {
            bail!("{self}: ssh could not reach it (`ssh {self}` must log in without a password)");
        }
        Ok(())
    }

    fn command(&self, cmd: &Cmd) -> Command {
        match self {
            Self::ThisComputer => {
                let (program, args) = cmd
                    .words
                    .split_first()
                    .expect("every command is made with its program first");
                let mut command = Command::new(program);
                command.args(args);
                command
            }
            Self::Host(host) => {
                let mut command = Command::new("ssh");
                command.args(["-o", "BatchMode=yes", host, &cmd.to_string()]);
                command
            }
        }
    }
}

impl fmt::Display for Machine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ThisComputer => f.write_str("this computer"),
            Self::Host(host) => f.write_str(host),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_words_stay_as_they_are() {
        let cmd = Cmd::new([
            "ditto",
            "-c",
            "-k",
            "/Users/me/Applications/Burrow.app",
            "x@y:2",
        ]);
        assert_eq!(
            cmd.to_string(),
            "ditto -c -k /Users/me/Applications/Burrow.app x@y:2"
        );
    }

    #[test]
    fn other_words_are_quoted_for_the_shell() {
        let cmd = Cmd::new([
            "scutil",
            "연구실의 Mac Studio",
            "kMDItemCFBundleIdentifier == 'x'",
            "=ls",
            "~",
            "",
        ]);
        assert_eq!(
            cmd.to_string(),
            r"scutil '연구실의 Mac Studio' 'kMDItemCFBundleIdentifier == '\''x'\''' '=ls' '~' ''"
        );
    }

    #[test]
    fn a_host_runs_the_line_through_ssh() {
        let command = Machine::Host("studio".to_owned())
            .command(&Cmd::new(["open", "/Applications/Burrow.app"]));
        assert_eq!(command.get_program(), "ssh");
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(
            args,
            [
                "-o",
                "BatchMode=yes",
                "studio",
                "open /Applications/Burrow.app"
            ]
        );
    }
}
