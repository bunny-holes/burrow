//! Translation between this computer, the services jeopseon tells and finds, and domain values. No I/O. jeopseon drops
//! a record that breaks a rule of DNS-SD and hands over each address with its port (and an IPv6 link-local one with its
//! scope); what is left is still a claim, and what its TXT means to Burrow is cleaned here.

use std::num::NonZeroU16;

use burrow_domain::{Computer, ComputerId, ComputerName, Nearby, Os, PortNumber};
use jeopseon::discovery::{Error, Found, InstanceName, Service, ServiceType, Txt};

const SERVICE_TYPE: &str = "_burrow._udp.local.";

/// The TXT `v` this version tells. Slice 1 only tells it; the `v` of a record heard is not read yet.
const PROTOCOL_VERSION: &str = "4";

/// One TXT pair is at most 255 bytes, and `name=` takes five of them. A 63-character emoji name is 252 bytes.
const NAME_MAX_BYTES: usize = 250;

/// The longest instance name, which is a DNS label. An id is a 64-character fingerprint, one more than fits.
const INSTANCE_MAX_BYTES: usize = 63;

pub(crate) fn service_type() -> ServiceType {
    ServiceType::new(SERVICE_TYPE).expect("Burrow's service type keeps the rules of DNS-SD")
}

/// This computer as a service: told under its id, waiting on `port`, and saying the rest in its TXT.
pub(crate) fn service(this_computer: &Computer, port: PortNumber) -> Result<Service, Error> {
    Ok(Service {
        instance: instance_name(&this_computer.id)?,
        port: NonZeroU16::new(port.get()).expect("a port number is never 0"),
        txt: Txt::new(txt(this_computer))?,
    })
}

/// The computer a service found describes, or `None` when its TXT has no id this version accepts and it is dropped.
pub(crate) fn nearby(found: Found) -> Option<Nearby> {
    let txt = &found.service.txt;
    let id = ComputerId::from_claim(txt.get("id")?)?;
    let name = txt
        .get("name")
        .and_then(ComputerName::from_claim)
        .unwrap_or_else(ComputerName::unnamed);
    let os = os_from_tag(txt.get("os"));
    Some(Nearby {
        computer: Computer { id, name, os },
        addresses: found.addresses,
    })
}

/// The TXT pairs that tell the network about this computer, in the order they are sent.
fn txt(this_computer: &Computer) -> [(&'static str, String); 4] {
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

/// The service instance name. It is the id and not the name: names may repeat, and may be longer than the 63 bytes an
/// instance name holds.
fn instance_name(id: &ComputerId) -> Result<InstanceName, Error> {
    InstanceName::new(cut_to_bytes(id.as_str(), INSTANCE_MAX_BYTES))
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
    use std::net::{Ipv4Addr, SocketAddr, SocketAddrV6};
    use std::num::NonZeroU16;

    use burrow_domain::{Computer, ComputerId, ComputerName, Nearby, Os, PortNumber};
    use jeopseon::discovery::{Found, InstanceName, Service, Txt};
    use proptest::prelude::*;

    use super::{NAME_MAX_BYTES, nearby, service, service_type};

    fn computer(id: &str, name: &str, os: Os) -> Computer {
        Computer {
            id: ComputerId::from_claim(id).expect("a test id is valid"),
            name: ComputerName::from_claim(name).expect("a test name has letters"),
            os,
        }
    }

    fn port() -> PortNumber {
        PortNumber::new(24801).expect("a test port is not 0")
    }

    fn address(last: u8) -> SocketAddr {
        SocketAddr::from((Ipv4Addr::new(192, 168, 0, last), 24801))
    }

    /// A service found with `pairs` as its TXT, on two addresses.
    fn found(pairs: &[(&str, &str)]) -> Found {
        Found {
            service: Service {
                instance: InstanceName::new("air").expect("a test instance name keeps the rules"),
                port: NonZeroU16::new(24801).expect("a test port is not 0"),
                txt: Txt::new(pairs.iter().copied()).expect("test pairs keep the rules"),
            },
            addresses: vec![address(1), address(2)],
        }
    }

    #[test]
    fn the_service_type_keeps_the_rules_of_dns_sd() {
        assert_eq!(service_type().as_str(), "_burrow._udp.local.");
    }

    #[test]
    fn this_computer_is_told_under_its_id_as_id_version_os_and_name() {
        let told = service(&computer("studio", "studio-mac", Os::Mac), port())
            .expect("jeopseon takes this computer");
        assert_eq!(told.instance.as_str(), "studio");
        assert_eq!(told.port.get(), 24801);
        assert_eq!(
            told.txt.iter().collect::<Vec<_>>(),
            [
                ("id", "studio"),
                ("v", "4"),
                ("os", "mac"),
                ("name", "studio-mac")
            ]
        );
    }

    #[test]
    fn the_longest_id_and_name_make_a_service_jeopseon_takes() {
        let long = "a1b2".repeat(16);
        let this_computer = Computer {
            id: ComputerId::from_claim(&long).expect("64 characters is the longest id"),
            name: ComputerName::from_claim(&"😀".repeat(63)).expect("emoji are visible"),
            os: Os::Other,
        };
        let told = service(&this_computer, port()).expect("jeopseon takes the longest service");
        assert_eq!(told.instance.as_str(), &long[..63]);
        assert!(
            told.txt
                .get("name")
                .is_some_and(|name| name.len() <= NAME_MAX_BYTES)
        );
    }

    #[test]
    fn a_service_found_becomes_a_computer_nearby() {
        let heard = nearby(found(&[
            ("id", "air"),
            ("v", "4"),
            ("os", "windows"),
            ("name", "air-13"),
        ]));
        assert_eq!(
            heard,
            Some(Nearby {
                computer: computer("air", "air-13", Os::Windows),
                addresses: vec![address(1), address(2)],
            })
        );
    }

    #[test]
    fn a_link_local_address_keeps_the_interface_it_was_heard_on() {
        let link_local = SocketAddrV6::new(
            "fe80::1".parse().expect("a test address is an IP"),
            24801,
            0,
            4,
        );
        let mut on_link = found(&[("id", "air")]);
        on_link.addresses = vec![link_local.into()];

        let heard = nearby(on_link).expect("the id is valid");

        assert_eq!(heard.addresses, [SocketAddr::V6(link_local)]);
        assert_eq!(heard.addresses_to_dial(), heard.addresses);
    }

    #[test]
    fn a_service_without_a_valid_id_is_dropped() {
        let too_long = "a".repeat(65);
        for pairs in [
            &[("name", "air-13")][..],
            &[("id", "")],
            &[("id", "has space")],
            &[("id", too_long.as_str())],
        ] {
            assert_eq!(nearby(found(pairs)), None, "{pairs:?} was taken");
        }
    }

    #[test]
    fn a_claimed_name_is_trimmed_and_a_missing_or_blank_one_is_unnamed() {
        let name =
            |pairs: &[(&str, &str)]| nearby(found(pairs)).expect("the id is valid").computer.name;
        assert_eq!(
            name(&[("id", "air"), ("name", "  air-13 ")]).as_str(),
            "air-13"
        );
        assert_eq!(name(&[("id", "air")]), ComputerName::unnamed());
        assert_eq!(
            name(&[("id", "air"), ("name", "   ")]),
            ComputerName::unnamed()
        );
    }

    #[test]
    fn an_os_this_version_does_not_know_is_other() {
        let os = |tag: Option<&str>| {
            let mut pairs = vec![("id", "air")];
            pairs.extend(tag.map(|tag| ("os", tag)));
            nearby(found(&pairs)).expect("the id is valid").computer.os
        };
        assert_eq!(os(Some("linux")), Os::Linux);
        assert_eq!(os(Some("mac")), Os::Mac);
        assert_eq!(os(Some("beos")), Os::Other);
        assert_eq!(os(None), Os::Other);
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
                let told = service(&this, port()).expect("jeopseon takes every name");
                prop_assert!(told.txt.get("name").is_some_and(|told| told.len() <= NAME_MAX_BYTES));
                let heard = nearby(Found { service: told, addresses: vec![address(1)] })
                    .expect("the id is valid")
                    .computer
                    .name;
                prop_assert!(name.as_str().starts_with(heard.as_str()));
                prop_assert!(!heard.as_str().is_empty());
            }
        }
    }
}
