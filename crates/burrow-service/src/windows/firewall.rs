//! The rule in Windows' firewall that lets other computers reach Burrow's core. The core runs as SYSTEM, so Windows never
//! asks anybody about it.

use std::ops::RangeInclusive;
use std::path::Path;

use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, VARIANT_TRUE};
use windows::Win32::NetworkManagement::WindowsFirewall::{
    INetFwPolicy2, INetFwRule, INetFwRules, NET_FW_ACTION_ALLOW, NET_FW_IP_PROTOCOL_UDP,
    NET_FW_RULE_DIR_IN, NetFwPolicy2, NetFwRule,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Ole::IEnumVARIANT;
use windows::Win32::System::Variant::{VARIANT, VT_DISPATCH};
use windows::core::{BSTR, Interface, Result};

use crate::firewall::{Networks, Scope, Senders};

/// Where computers nearby are heard. Burrow hears them on a socket of its own, not through Windows' mDNS.
const MDNS_PORT: u16 = 5353;

const DESCRIPTION: &str =
    "Lets the other computers on your desk reach Burrow. Put here by `burrow service install`.";

/// The firewall's rules of one name.
pub(super) struct Rules {
    name: BSTR,
    policy: INetFwPolicy2,
    /// The rules of every name.
    every: INetFwRules,
    // Last, so that COM is left after everything made in it is gone.
    _com: Com,
}

impl Rules {
    pub(super) fn named(name: &str) -> Result<Self> {
        let com = Com::enter()?;
        // SAFETY: COM is entered on this thread, and left after the policy and its rules are dropped.
        let policy: INetFwPolicy2 =
            unsafe { CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER) }?;
        // SAFETY: the policy is a live one of this thread.
        let every = unsafe { policy.Rules() }?;
        Ok(Self {
            name: name.into(),
            policy,
            every,
            _com: com,
        })
    }

    /// The kinds of network this computer is on now.
    pub(super) fn networks_now(&self) -> Result<Networks> {
        // SAFETY: the policy is a live one of this thread.
        unsafe { self.policy.CurrentProfileTypes() }.map(Networks::from_bits)
    }

    /// Whom the rule for `program` lets in; none when it has no rule. Windows makes rules of the same name for a Burrow
    /// somebody started by hand, so the program tells them apart.
    pub(super) fn scope_for(&self, program: &Path) -> Result<Option<Scope>> {
        for rule in self.all()? {
            // SAFETY: the rule is a live one of this thread.
            let of = unsafe { rule.ApplicationName() }?;
            if !of
                .to_string()
                .eq_ignore_ascii_case(&program.to_string_lossy())
            {
                continue;
            }
            // SAFETY: as above.
            let (networks, addresses) = unsafe { (rule.Profiles()?, rule.RemoteAddresses()?) };
            return Ok(Some(Scope {
                networks: Networks::from_bits(networks),
                from: Senders::of_rule(addresses.to_string()),
            }));
        }
        Ok(None)
    }

    /// Lets the computers in `scope` reach `program` where it `listens` and hears those nearby, in place of every rule
    /// of this name.
    pub(super) fn put(
        &self,
        program: &Path,
        listens: &RangeInclusive<u16>,
        scope: &Scope,
    ) -> Result<()> {
        self.remove()?;
        let ports = format!("{MDNS_PORT},{}-{}", listens.start(), listens.end());
        // SAFETY: COM is entered on this thread, and the rule is dropped here. Its ports are said after the protocol they
        // are of, as Windows wants it.
        unsafe {
            let rule: INetFwRule = CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER)?;
            rule.SetName(&self.name)?;
            rule.SetDescription(&DESCRIPTION.into())?;
            rule.SetApplicationName(&BSTR::from(program.to_string_lossy().as_ref()))?;
            rule.SetProtocol(NET_FW_IP_PROTOCOL_UDP.0)?;
            rule.SetLocalPorts(&ports.into())?;
            rule.SetRemoteAddresses(&scope.from.addresses().into())?;
            rule.SetDirection(NET_FW_RULE_DIR_IN)?;
            rule.SetProfiles(scope.networks.bits())?;
            rule.SetAction(NET_FW_ACTION_ALLOW)?;
            rule.SetEnabled(VARIANT_TRUE)?;
            self.every.Add(&rule)
        }
    }

    /// Takes off every rule of this name.
    pub(super) fn remove(&self) -> Result<()> {
        // Windows takes one off at a time.
        for _ in self.all()? {
            // SAFETY: the rules are live ones of this thread.
            unsafe { self.every.Remove(&self.name) }?;
        }
        Ok(())
    }

    fn all(&self) -> Result<Vec<INetFwRule>> {
        // SAFETY: the rules are live ones of this thread.
        let walk: IEnumVARIANT = unsafe { self.every._NewEnum() }?.cast()?;
        let mut found = Vec::new();
        loop {
            let mut next = [VARIANT::default()];
            let mut count = 0;
            // SAFETY: there is room for the one asked for, and for how many came.
            unsafe { walk.Next(&mut next, &raw mut count) }.ok()?;
            if count == 0 {
                return Ok(found);
            }
            let Some(rule) = rule_in(&next[0]) else {
                continue;
            };
            // SAFETY: the rule is a live one of this thread.
            if unsafe { rule.Name() }? == self.name {
                found.push(rule);
            }
        }
    }
}

fn rule_in(variant: &VARIANT) -> Option<INetFwRule> {
    if variant.vt() != VT_DISPATCH {
        return None;
    }
    // SAFETY: its kind says that this is the member that is set.
    let object = unsafe { &variant.Anonymous.Anonymous.Anonymous.pdispVal };
    object.as_ref()?.cast().ok()
}

/// COM on this thread, until it is dropped.
struct Com {
    entered: bool,
}

impl Com {
    fn enter() -> Result<Self> {
        // SAFETY: only sets up this thread, and `drop` undoes it on the same one.
        let entered = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if entered == RPC_E_CHANGED_MODE {
            // Somebody set it up the other way, which does for the firewall too, and it is theirs to leave.
            return Ok(Self { entered: false });
        }
        entered.ok()?;
        Ok(Self { entered: true })
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.entered {
            // SAFETY: undoes the one `enter` that worked, on the same thread: a `Com` is never sent to another.
            unsafe { CoUninitialize() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Another name than Burrow's, and a program that is not there, so nothing is let in meanwhile.
    #[test]
    #[ignore = "puts a rule in the firewall for a moment, as an administrator"]
    fn a_rule_is_read_as_it_was_put_and_only_for_its_program() {
        let rules = Rules::named("Burrow test rule").expect("the firewall answers");
        let program = Path::new(r"C:\Program Files\Burrow test\nobody.exe");
        let scope = |networks, from| Scope {
            networks,
            from: Senders::parse(from).expect("test addresses are ones"),
        };
        rules.remove().expect("an administrator takes rules off");
        assert_eq!(rules.scope_for(program).expect("it is read"), None);

        for wanted in [
            scope(Networks::PRIVATE, "anyone"),
            scope(Networks::ALL, "anyone"),
            scope(Networks::from_bits(2), "192.168.0.7,LocalSubnet"),
            scope(Networks::PRIVATE, "100.64.0.0/10,fd7a:115c:a1e0::/48"),
        ] {
            rules
                .put(program, &(24800..=24809), &wanted)
                .expect("an administrator puts rules in");
            let read = rules
                .scope_for(program)
                .expect("it is read")
                .expect("it is there");
            assert_eq!(read.networks, wanted.networks);
            // Windows writes a subnet with its mask. What it says is taken back as it is, at the next install.
            rules
                .put(program, &(24800..=24809), &read)
                .expect("what Windows says it takes");
            assert_eq!(rules.scope_for(program).expect("it is read"), Some(read));
            assert_eq!(rules.all().expect("they are read").len(), 1);
        }
        let other = Path::new(r"C:\Program Files\Burrow test\somebody else.exe");
        assert_eq!(rules.scope_for(other).expect("it is read"), None);

        rules.remove().expect("an administrator takes rules off");
        assert_eq!(rules.all().expect("they are read").len(), 0);
    }

    #[test]
    fn this_computer_is_on_some_network_or_none() {
        let rules = Rules::named("Burrow test rule").expect("the firewall answers");

        rules.networks_now().expect("anybody may read them");
    }
}
