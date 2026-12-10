//! This computer, as it introduces itself on the desk.

use burrow_domain::{Computer, ComputerId, ComputerName, Fingerprint, Os};

/// This build's OS, which is the OS this computer runs.
const OS: Os = if cfg!(target_os = "macos") {
    Os::Mac
} else if cfg!(target_os = "windows") {
    Os::Windows
} else if cfg!(target_os = "linux") {
    Os::Linux
} else {
    Os::Other
};

/// Known by its fingerprint, the host's name as it is, this build's OS.
pub(crate) fn new(fingerprint: Fingerprint) -> Computer {
    Computer {
        id: ComputerId::from_fingerprint(fingerprint),
        name: name_from(&gethostname::gethostname().to_string_lossy()),
        os: OS,
    }
}

fn name_from(host: &str) -> ComputerName {
    ComputerName::from_claim(host).unwrap_or_else(ComputerName::unnamed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_computer_is_known_by_its_fingerprint() {
        let fingerprint = Fingerprint::from_sha256([7; 32]);

        assert_eq!(
            new(fingerprint).id,
            ComputerId::from_fingerprint(fingerprint)
        );
    }

    #[test]
    fn a_host_name_is_cleaned_and_an_empty_one_is_unnamed() {
        assert_eq!(name_from(" desk-pc\n").as_str(), "desk-pc");
        assert_eq!(name_from(""), ComputerName::unnamed());
    }

    #[test]
    fn this_computer_runs_this_builds_os() {
        #[cfg(target_os = "macos")]
        let expected = Os::Mac;
        #[cfg(target_os = "windows")]
        let expected = Os::Windows;
        #[cfg(target_os = "linux")]
        let expected = Os::Linux;
        #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
        let expected = Os::Other;

        assert_eq!(new(Fingerprint::from_sha256([0; 32])).os, expected);
    }
}
