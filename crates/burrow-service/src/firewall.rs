//! Whom Windows' firewall lets in to Burrow's core, which runs as SYSTEM (#127): on which networks, and from which
//! addresses. The person who installs the service says so, and what they leave out stays as the rule there has it. It is
//! decided here, and `windows::firewall` only reads the rule and puts it in place.

use std::fmt;
use std::net::IpAddr;

/// Kinds of network as Windows tells them apart, in the bits its firewall keeps them in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Networks(i32);

impl Networks {
    const DOMAIN_BIT: i32 = 1;
    const PRIVATE_BIT: i32 = 2;
    const PUBLIC_BIT: i32 = 4;

    /// Networks somebody marked as private, and those of a domain.
    pub const PRIVATE: Self = Self(Self::PRIVATE_BIT | Self::DOMAIN_BIT);
    /// Those Windows takes for public too, as it does with any network nobody marked.
    pub const ALL: Self = Self(Self::PRIVATE.0 | Self::PUBLIC_BIT);

    /// Bits Windows has no kind for are left out: it writes "every network" as all of them.
    pub fn from_bits(bits: i32) -> Self {
        Self(bits & Self::ALL.0)
    }

    pub fn bits(self) -> i32 {
        self.0
    }

    /// Whether `other` has a kind that is not among these.
    fn leave_out(self, other: Self) -> bool {
        other.0 & !self.0 != 0
    }
}

impl fmt::Display for Networks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if *self == Self::ALL {
            return f.write_str("every network");
        }
        let kinds: Vec<&str> = [
            (Self::PRIVATE_BIT, "private"),
            (Self::DOMAIN_BIT, "domain"),
            (Self::PUBLIC_BIT, "public"),
        ]
        .into_iter()
        .filter_map(|(bit, kind)| (self.0 & bit != 0).then_some(kind))
        .collect();
        write!(f, "{} networks", kinds.join(" and "))
    }
}

/// Which computers are let in, by their addresses, in the words of Windows' firewall.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Senders(String);

impl Senders {
    const ANYONE: &str = "*";

    pub fn anyone() -> Self {
        Self(Self::ANYONE.into())
    }

    /// What a person wrote: `anyone`, or addresses, subnets and `LocalSubnet` with commas between them.
    pub fn parse(text: &str) -> Option<Self> {
        if text.eq_ignore_ascii_case("anyone") {
            return Some(Self::anyone());
        }
        text.split(',')
            .all(is_address)
            .then(|| Self(text.to_owned()))
    }

    /// What the firewall says of a rule.
    pub fn of_rule(addresses: String) -> Self {
        Self(addresses)
    }

    /// As the firewall takes them.
    pub fn addresses(&self) -> &str {
        &self.0
    }
}

/// An address, a subnet as `192.168.0.0/24`, or Windows' own word for the networks this computer is on.
fn is_address(text: &str) -> bool {
    let (address, length) = match text.split_once('/') {
        Some((address, length)) => (address, Some(length)),
        None => (text, None),
    };
    match address.parse() {
        Ok(address) => length.is_none_or(|length| is_length(length, address)),
        Err(_) => text.eq_ignore_ascii_case("LocalSubnet"),
    }
}

fn is_length(length: &str, address: IpAddr) -> bool {
    let most = if address.is_ipv4() { 32 } else { 128 };
    length.parse::<u8>().is_ok_and(|length| length <= most)
}

/// Whom a rule lets in.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Scope {
    pub networks: Networks,
    pub from: Senders,
}

/// What the person who installs the service said of whom to let in.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Choice {
    pub networks: Option<Networks>,
    pub from: Option<Senders>,
}

impl Choice {
    /// The scope to put in place: what was said, else what the rule there has, else anyone on private networks.
    #[cfg_attr(
        not(any(windows, test)),
        expect(dead_code, reason = "only Windows has the service")
    )]
    pub(crate) fn over(self, there: Option<Scope>) -> Scope {
        let there = there.unwrap_or_else(|| Scope {
            networks: Networks::PRIVATE,
            from: Senders::anyone(),
        });
        Scope {
            networks: self.networks.unwrap_or(there.networks),
            from: self.from.unwrap_or(there.from),
        }
    }
}

/// The rule, and the networks this computer is on now: what a terminal says of the two.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Firewall {
    /// None when there is no rule.
    pub rule: Option<Scope>,
    pub on: Networks,
}

impl fmt::Display for Firewall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(rule) = &self.rule else {
            return writeln!(
                f,
                "firewall: no rule, so other computers cannot reach this one"
            );
        };
        write!(f, "firewall: lets other computers in on {}", rule.networks)?;
        if rule.from != Senders::anyone() {
            write!(f, ", from {}", rule.from.addresses())?;
        }
        writeln!(f)?;
        if rule.networks.leave_out(self.on) {
            // Windows takes a network for public until somebody says otherwise, the one at home too.
            writeln!(
                f,
                "          This computer is on a network Windows takes for public, and they cannot reach it there.\n\
                 \x20         If it is your own network, mark it as private in Settings › Network & internet, or run\n\
                 \x20         `burrow service install --networks all` as administrator."
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(networks: Networks, from: &str) -> Scope {
        Scope {
            networks,
            from: Senders::parse(from).expect("test addresses are ones"),
        }
    }

    #[test]
    fn a_new_rule_lets_anyone_in_on_private_networks_only() {
        assert_eq!(
            Choice::default().over(None),
            scope(Networks::PRIVATE, "anyone")
        );
    }

    /// A rule of an earlier build is open on every network, and so stays when the network at hand is public.
    #[test]
    fn what_was_not_said_stays_as_the_rule_there_has_it() {
        let there = scope(Networks::ALL, "100.64.0.0/10");
        let networks = Choice {
            networks: Some(Networks::PRIVATE),
            from: None,
        };
        let from = Choice {
            networks: None,
            from: Some(Senders::anyone()),
        };

        assert_eq!(Choice::default().over(Some(there.clone())), there);
        assert_eq!(
            networks.over(Some(there.clone())),
            scope(Networks::PRIVATE, "100.64.0.0/10")
        );
        assert_eq!(from.over(Some(there)), scope(Networks::ALL, "anyone"));
    }

    #[test]
    fn addresses_and_subnets_are_let_in_and_other_words_are_not_understood() {
        for text in [
            "anyone",
            "192.168.0.7",
            "192.168.0.0/24,fd7a:115c:a1e0::/48",
            "LocalSubnet",
            "localsubnet,100.64.0.0/10",
        ] {
            assert!(Senders::parse(text).is_some(), "{text}");
        }
        for text in [
            "",
            "studio",
            "192.168.0.7,",
            "192.168.0.0/33",
            "fd00::/129",
            "192.168.0.0/x",
            "LocalSubnet/24",
            "192.168.0.7 remoteport=any",
        ] {
            assert_eq!(Senders::parse(text), None, "{text}");
        }
    }

    #[test]
    fn windows_every_network_is_all_there_are() {
        assert_eq!(Networks::from_bits(0x7fff_ffff), Networks::ALL);
        assert_eq!(Networks::from_bits(3), Networks::PRIVATE);
    }

    #[test]
    fn networks_are_named_as_windows_names_them() {
        assert_eq!(Networks::ALL.to_string(), "every network");
        assert_eq!(Networks::PRIVATE.to_string(), "private and domain networks");
        assert_eq!(
            Networks::from_bits(6).to_string(),
            "private and public networks"
        );
    }

    #[test]
    fn a_public_network_that_is_left_out_is_said_with_what_to_do() {
        let on_a_public_network = |networks| {
            Firewall {
                rule: Some(scope(networks, "anyone")),
                on: Networks::from_bits(6),
            }
            .to_string()
        };

        let left_out = on_a_public_network(Networks::PRIVATE);
        assert!(left_out.starts_with(
            "firewall: lets other computers in on private and domain networks\n          This computer is on"
        ));
        assert!(left_out.contains("`burrow service install --networks all`"));
        assert_eq!(
            on_a_public_network(Networks::ALL),
            "firewall: lets other computers in on every network\n"
        );
    }

    #[test]
    fn the_addresses_let_in_are_said_unless_they_are_all() {
        let firewall = Firewall {
            rule: Some(scope(Networks::PRIVATE, "192.168.0.7,LocalSubnet")),
            on: Networks::PRIVATE,
        };

        assert_eq!(
            firewall.to_string(),
            "firewall: lets other computers in on private and domain networks, from 192.168.0.7,LocalSubnet\n"
        );
    }

    #[test]
    fn without_a_rule_nobody_gets_in() {
        let firewall = Firewall {
            rule: None,
            on: Networks::PRIVATE,
        };

        assert!(firewall.to_string().contains("no rule"));
    }
}
