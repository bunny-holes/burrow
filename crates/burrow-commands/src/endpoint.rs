//! Where the running app takes commands. On macOS and Linux a Unix socket in the user's data folder, which only they
//! can enter. On Windows a named pipe: pipes are one namespace for every session of the computer, so a terminal that
//! SSH opened reaches the core that runs for the computer's screen. A terminal checks who made it before it says
//! anything.

use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;

/// The place of a running Burrow.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Endpoint {
    #[cfg(unix)]
    path: PathBuf,
    #[cfg(not(unix))]
    name: String,
    #[cfg(not(unix))]
    served_by: ServedBy,
}

/// Who makes the pipe, and with that who may open it.
#[cfg(not(unix))]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ServedBy {
    /// The user whose Burrow it is, who alone may open it.
    ThisUser,
    /// The system, for everyone signed in to this computer.
    TheSystem,
}

impl Endpoint {
    /// The endpoint of the Burrow that keeps its files in `folder` and runs as this user.
    pub fn of_data_folder(folder: &Path) -> Self {
        #[cfg(unix)]
        {
            Self {
                path: folder.join("burrow.sock"),
            }
        }
        #[cfg(not(unix))]
        {
            // Another user's Burrow, or one with another data folder, has another name.
            let folder = folder.to_string_lossy().to_lowercase();
            Self {
                name: format!(r"\\.\pipe\burrow-{:016x}", fnv1a(folder.as_bytes())),
                served_by: ServedBy::ThisUser,
            }
        }
    }

    /// The endpoint of the one core Burrow's service runs on this computer. Whoever is signed in may ask it, at the
    /// screen, over Remote Desktop or over SSH: each did so with an account of this computer, as for the desk window
    /// (#131).
    #[cfg(windows)]
    pub fn of_this_computer() -> Self {
        Self {
            // The app's id, which no other program has reason to use.
            name: r"\\.\pipe\io.github.bunny-holes.burrow.commands".to_owned(),
            served_by: ServedBy::TheSystem,
        }
    }

    #[cfg(unix)]
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    #[cfg(not(unix))]
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    #[cfg(not(unix))]
    pub(crate) fn served_by(&self) -> ServedBy {
        self.served_by
    }
}

impl std::fmt::Display for Endpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        #[cfg(unix)]
        {
            write!(f, "{}", self.path.display())
        }
        #[cfg(not(unix))]
        {
            f.write_str(&self.name)
        }
    }
}

/// FNV-1a, 64 bits: the same name from the same folder on every start, with no dependency for it.
#[cfg(any(not(unix), test))]
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv1a_matches_its_published_values() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
    }

    #[cfg(unix)]
    #[test]
    fn the_socket_is_in_the_data_folder() {
        let endpoint = Endpoint::of_data_folder(Path::new("/home/me/.local/share/burrow"));
        assert_eq!(
            endpoint.path(),
            Path::new("/home/me/.local/share/burrow/burrow.sock")
        );
    }
}
