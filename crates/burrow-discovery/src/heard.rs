//! What the browser finds, told as the port's events. No I/O.

use std::collections::HashMap;

use burrow_app::port::discovery::Event;
use burrow_domain::ComputerId;
use jeopseon::discovery::{self as mdns, InstanceName};

use crate::record;

/// The computers heard so far, by the instance names they were heard under: a goodbye names only the instance.
#[derive(Default)]
pub(crate) struct Heard {
    computers: HashMap<InstanceName, ComputerId>,
}

impl Heard {
    /// Gives `send` what `found` means for the port: a computer heard, or one gone. A service that stops standing for
    /// the computer it was heard as, because its id changed or is no longer valid, is that computer gone.
    pub(crate) fn tell(&mut self, found: mdns::Event, mut send: impl FnMut(Event)) {
        match found {
            mdns::Event::Appeared(found) | mdns::Event::Changed(found) => {
                let instance = found.service.instance.clone();
                let Some(nearby) = record::nearby(found) else {
                    // A claim may hold anything, so it is shown only as Debug.
                    tracing::info!(
                        ?instance,
                        "a record nearby was left out: it had no valid id"
                    );
                    if let Some(before) = self.computers.remove(&instance) {
                        send(Event::Gone(before));
                    }
                    return;
                };
                let id = nearby.computer.id.clone();
                if let Some(before) = self.computers.insert(instance, id.clone())
                    && before != id
                {
                    send(Event::Gone(before));
                }
                send(Event::Heard(nearby));
            }
            mdns::Event::Gone(instance) => {
                if let Some(id) = self.computers.remove(&instance) {
                    send(Event::Gone(id));
                }
            }
            // Such as `Refused`, which only a browser through the system's DNS-SD tells (iOS), not the mDNS one Burrow
            // starts.
            _ => tracing::debug!("a discovery event this version does not act on: left out"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, SocketAddr};
    use std::num::NonZeroU16;

    use burrow_domain::{Computer, ComputerName, Nearby, Os};
    use jeopseon::discovery::{Found, Service, Txt};

    use super::*;

    fn instance(name: &str) -> InstanceName {
        InstanceName::new(name).expect("a test instance name keeps the rules")
    }

    fn id(text: &str) -> ComputerId {
        ComputerId::from_claim(text).expect("a test id is valid")
    }

    fn address() -> SocketAddr {
        SocketAddr::from((Ipv4Addr::new(192, 168, 0, 2), 24801))
    }

    /// A service found under `name` whose TXT claims the id `claimed`.
    fn found(name: &str, claimed: &str) -> Found {
        Found {
            service: Service {
                instance: instance(name),
                port: NonZeroU16::new(24801).expect("a test port is not 0"),
                txt: Txt::new([("id", claimed), ("os", "mac"), ("name", "air-13")])
                    .expect("test pairs keep the rules"),
            },
            addresses: vec![address()],
        }
    }

    fn nearby(claimed: &str) -> Nearby {
        Nearby {
            computer: Computer {
                id: id(claimed),
                name: ComputerName::from_claim("air-13").expect("a test name has letters"),
                os: Os::Mac,
            },
            addresses: vec![address()],
        }
    }

    /// What a service that means nothing to the port is told as.
    const NOTHING: [Event; 0] = [];

    fn told(heard: &mut Heard, found: mdns::Event) -> Vec<Event> {
        let mut told = Vec::new();
        heard.tell(found, |event| told.push(event));
        told
    }

    #[test]
    fn a_service_found_is_a_computer_heard_and_its_goodbye_the_computer_gone() {
        let mut heard = Heard::default();

        assert_eq!(
            told(&mut heard, mdns::Event::Appeared(found("air", "air"))),
            [Event::Heard(nearby("air"))]
        );
        assert_eq!(
            told(&mut heard, mdns::Event::Gone(instance("air"))),
            [Event::Gone(id("air"))]
        );
        assert_eq!(
            told(&mut heard, mdns::Event::Gone(instance("air"))),
            NOTHING
        );
    }

    #[test]
    fn a_service_that_changes_is_heard_again() {
        let mut heard = Heard::default();
        told(&mut heard, mdns::Event::Appeared(found("air", "air")));

        assert_eq!(
            told(&mut heard, mdns::Event::Changed(found("air", "air"))),
            [Event::Heard(nearby("air"))]
        );
    }

    #[test]
    fn a_goodbye_is_told_as_the_whole_id_though_the_instance_holds_only_63_bytes() {
        let long = "a1b2".repeat(16);
        let mut heard = Heard::default();
        told(&mut heard, mdns::Event::Appeared(found(&long[..63], &long)));

        assert_eq!(
            told(&mut heard, mdns::Event::Gone(instance(&long[..63]))),
            [Event::Gone(id(&long))]
        );
    }

    #[test]
    fn a_service_without_a_valid_id_is_not_heard_and_its_goodbye_says_nothing() {
        let mut heard = Heard::default();

        assert_eq!(
            told(&mut heard, mdns::Event::Appeared(found("air", "has space"))),
            NOTHING
        );
        assert_eq!(
            told(&mut heard, mdns::Event::Gone(instance("air"))),
            NOTHING
        );
    }

    #[test]
    fn a_service_whose_id_changes_or_turns_invalid_is_the_computer_it_stood_for_gone() {
        let mut heard = Heard::default();
        told(&mut heard, mdns::Event::Appeared(found("air", "air")));

        assert_eq!(
            told(&mut heard, mdns::Event::Changed(found("air", "air-2"))),
            [Event::Gone(id("air")), Event::Heard(nearby("air-2"))]
        );
        assert_eq!(
            told(&mut heard, mdns::Event::Changed(found("air", "has space"))),
            [Event::Gone(id("air-2"))]
        );
        assert_eq!(
            told(&mut heard, mdns::Event::Gone(instance("air"))),
            NOTHING
        );
    }
}
