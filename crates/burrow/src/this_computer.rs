//! This computer, as it introduces itself on the desk.

use burrow_domain::{Computer, ComputerId, ComputerName, Os};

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

/// A new id for each start, the host's name as it is, this build's OS.
pub(crate) fn new() -> Result<Computer, getrandom::Error> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes)?;
    Ok(Computer {
        id: id_from(bytes),
        name: name_from(&gethostname::gethostname().to_string_lossy()),
        os: OS,
    })
}

fn id_from(bytes: [u8; 16]) -> ComputerId {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let hex: String = bytes
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 0xf])
        .map(|nibble| char::from(DIGITS[usize::from(nibble)]))
        .collect();
    ComputerId::from_claim(&hex).expect(
        "thirty-two lowercase hex digits are ASCII letters and digits, within the longest id",
    )
}

fn name_from(host: &str) -> ComputerName {
    ComputerName::from_claim(host).unwrap_or_else(ComputerName::unnamed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_thirty_two_hex_digits_the_network_accepts() {
        let id = id_from([0xab; 16]);

        assert_eq!(id.as_str(), "ab".repeat(16));
        assert_eq!(ComputerId::from_claim(id.as_str()), Some(id));
    }

    #[test]
    fn two_starts_make_two_ids() {
        let first = new().expect("the OS gives random bytes");
        let second = new().expect("the OS gives random bytes");

        assert_ne!(first.id, second.id);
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

        assert_eq!(new().expect("the OS gives random bytes").os, expected);
    }
}
