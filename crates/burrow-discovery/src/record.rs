//! Translation between mDNS records and domain values. No I/O: what the network says is a claim, cleaned here.

use std::net::IpAddr;

use burrow_domain::{Computer, ComputerId, ComputerName, Nearby, Os, PortNumber};

pub(crate) const SERVICE_TYPE: &str = "_burrow._udp.local.";

/// The TXT `v` this version tells. Slice 1 only tells it; the `v` of a record heard is not read yet.
const PROTOCOL_VERSION: &str = "2";

/// One TXT line is at most 255 bytes, and `name=` takes five of them. A 63-character emoji name is 252 bytes.
const NAME_MAX_BYTES: usize = 250;

/// The longest DNS label. An id is a 64-character fingerprint, one more than fits.
const LABEL_MAX_BYTES: usize = 63;

/// What a record says about a computer, as the network claims it: nothing is checked yet.
pub(crate) struct Claim<'a> {
    pub(crate) id: Option<&'a str>,
    pub(crate) name: Option<&'a str>,
    pub(crate) os: Option<&'a str>,
    pub(crate) port: u16,
    pub(crate) addresses: Vec<IpAddr>,
}

/// The TXT properties that tell the network about this computer, in the order they are sent.
pub(crate) fn txt(this_computer: &Computer) -> [(&'static str, String); 4] {
    [
        ("id", this_computer.id.as_str().to_owned()),
        ("v", PROTOCOL_VERSION.to_owned()),
        ("os", os_tag(this_computer.os).to_owned()),
        (
            "name",
            cut_to_bytes(this_computer.name.as_str(), NAME_MAX_BYTES).to_owned(),
        ),
    ]
}

/// The service instance name and host label. It is the id and not the name: names may repeat, and may be longer
/// than the 63 bytes a label holds.
pub(crate) fn label(id: &ComputerId) -> &str {
    cut_to_bytes(id.as_str(), LABEL_MAX_BYTES)
}

/// The computer a record describes, or `None` when it has no id or port this version accepts and is dropped.
pub(crate) fn nearby(claim: Claim<'_>) -> Option<Nearby> {
    let id = ComputerId::from_claim(claim.id?)?;
    let port = PortNumber::new(claim.port)?;
    let name = claim
        .name
        .and_then(ComputerName::from_claim)
        .unwrap_or_else(ComputerName::unnamed);
    // mdns-sd hands addresses over in a hash set, in a different order each time, and the shelf takes a change in
    // `Nearby` for a change on the network.
    let mut addresses = claim.addresses;
    addresses.sort();
    addresses.dedup();
    Some(Nearby {
        computer: Computer {
            id,
            name,
            os: os_from_tag(claim.os),
        },
        addresses,
        port,
    })
}

fn os_tag(os: Os) -> &'static str {
    match os {
        Os::Mac => "mac",
        Os::Windows => "windows",
        Os::Linux => "linux",
        Os::Other => "other",
    }
}

fn os_from_tag(tag: Option<&str>) -> Os {
    match tag {
        Some("mac") => Os::Mac,
        Some("windows") => Os::Windows,
        Some("linux") => Os::Linux,
        _ => Os::Other,
    }
}

/// The longest start of `text` that fits `max` bytes and does not split a character.
fn cut_to_bytes(text: &str, max: usize) -> &str {
    let end = (0..=max.min(text.len()))
        .rev()
        .find(|&end| text.is_char_boundary(end))
        .unwrap_or(0);
    &text[..end]
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use burrow_domain::{Computer, ComputerId, ComputerName, Nearby, Os, PortNumber};
    use proptest::prelude::*;

    use super::{Claim, NAME_MAX_BYTES, label, nearby, txt};

    fn computer(id: &str, name: &str, os: Os) -> Computer {
        Computer {
            id: ComputerId::from_claim(id).expect("a test id is valid"),
            name: ComputerName::from_claim(name).expect("a test name has letters"),
            os,
        }
    }

    fn address(last: u8) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(192, 168, 0, last))
    }

    fn claim<'a>(id: Option<&'a str>, name: Option<&'a str>, os: Option<&'a str>) -> Claim<'a> {
        Claim {
            id,
            name,
            os,
            port: 24801,
            addresses: vec![address(1)],
        }
    }

    #[test]
    fn this_computer_is_told_as_id_version_os_and_name() {
        let told = txt(&computer("studio", "studio-mac", Os::Mac));
        let told: Vec<(&str, &str)> = told.iter().map(|(k, v)| (*k, v.as_str())).collect();
        assert_eq!(
            told,
            [
                ("id", "studio"),
                ("v", "2"),
                ("os", "mac"),
                ("name", "studio-mac")
            ]
        );
    }

    #[test]
    fn a_claim_becomes_a_computer_nearby() {
        let heard = nearby(Claim {
            id: Some("air"),
            name: Some("air-13"),
            os: Some("windows"),
            port: 24801,
            addresses: vec![address(2), address(1), address(1)],
        });
        assert_eq!(
            heard,
            Some(Nearby {
                computer: computer("air", "air-13", Os::Windows),
                addresses: vec![address(1), address(2)],
                port: PortNumber::new(24801).expect("a test port is not 0"),
            })
        );
    }

    #[test]
    fn a_claim_without_a_valid_id_is_dropped() {
        for id in [None, Some(""), Some("has space")] {
            assert_eq!(nearby(claim(id, Some("air-13"), Some("mac"))), None);
        }
    }

    #[test]
    fn a_claim_without_a_port_is_dropped() {
        let mut no_port = claim(Some("air"), Some("air-13"), Some("mac"));
        no_port.port = 0;
        assert_eq!(nearby(no_port), None);
    }

    #[test]
    fn a_claimed_name_is_cleaned_and_a_missing_one_is_unnamed() {
        let name = |claimed| {
            nearby(claim(Some("air"), claimed, Some("mac")))
                .expect("the id is valid")
                .computer
                .name
        };
        assert_eq!(name(Some("  air\u{7}-13 ")).as_str(), "air-13");
        assert_eq!(name(None), ComputerName::unnamed());
        assert_eq!(name(Some("\u{1b}")), ComputerName::unnamed());
    }

    #[test]
    fn an_os_this_version_does_not_know_is_other() {
        let os = |tag| {
            nearby(claim(Some("air"), None, tag))
                .expect("the id is valid")
                .computer
                .os
        };
        assert_eq!(os(Some("linux")), Os::Linux);
        assert_eq!(os(Some("mac")), Os::Mac);
        assert_eq!(os(Some("beos")), Os::Other);
        assert_eq!(os(None), Os::Other);
    }

    #[test]
    fn a_long_id_makes_a_label_that_fits_dns() {
        let long = "a1b2".repeat(16);
        let id = ComputerId::from_claim(&long).expect("64 characters is the longest id");
        assert_eq!(label(&id).len(), 63);
        assert!(long.starts_with(label(&id)));
    }

    proptest! {
        #[test]
        fn a_name_crosses_txt_and_comes_back_cleaned(claimed in any::<String>()) {
            if let Some(name) = ComputerName::from_claim(&claimed) {
                let this = Computer {
                    id: ComputerId::from_claim("studio").expect("a test id is valid"),
                    name: name.clone(),
                    os: Os::Mac,
                };
                let told = txt(&this);
                let told_name = told[3].1.as_str();
                prop_assert!(told_name.len() <= NAME_MAX_BYTES);
                let heard = nearby(claim(Some("studio"), Some(told_name), Some("mac")))
                    .expect("the id is valid")
                    .computer
                    .name;
                prop_assert!(name.as_str().starts_with(heard.as_str()));
                prop_assert!(!heard.as_str().is_empty());
            }
        }
    }
}
