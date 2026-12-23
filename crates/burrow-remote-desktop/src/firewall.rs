//! Windows's firewall, and the rules it has for Remote Desktop.

#![expect(unsafe_code, reason = "the firewall is reached through COM only")]

use std::marker::PhantomData;

use windows::Win32::Foundation::VARIANT_TRUE;
use windows::Win32::NetworkManagement::WindowsFirewall::{
    INetFwPolicy2, NET_FW_PROFILE_TYPE2, NET_FW_PROFILE2_ALL, NET_FW_PROFILE2_DOMAIN,
    NET_FW_PROFILE2_PRIVATE, NET_FW_PROFILE2_PUBLIC, NetFwPolicy2,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::core::{BSTR, Result};

/// The group of the firewall's own Remote Desktop rules, by the name Windows has for it in every language.
const REMOTE_DESKTOP: &str = "@FirewallAPI.dll,-28752";

const PROFILES: [NET_FW_PROFILE_TYPE2; 3] = [
    NET_FW_PROFILE2_DOMAIN,
    NET_FW_PROFILE2_PRIVATE,
    NET_FW_PROFILE2_PUBLIC,
];

/// The firewall, on the thread that opened it.
pub(crate) struct Firewall {
    policy: INetFwPolicy2,
    /// After `policy`, so COM ends once the interface is let go.
    _com: Com,
}

impl Firewall {
    pub(crate) fn open() -> Result<Self> {
        let com = Com::start()?;
        // SAFETY: COM runs on this thread for as long as `com` lives, and the interface is let go before it.
        let policy = unsafe { CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)? };
        Ok(Self { policy, _com: com })
    }

    /// Whether Remote Desktop gets through on every network this computer is on now: the firewall is off there, or its
    /// rules for Remote Desktop are on and nothing keeps every connection out. A rule of the user's own that blocks it is
    /// not seen.
    pub(crate) fn lets_remote_desktop_in(&self) -> Result<bool> {
        let group = BSTR::from(REMOTE_DESKTOP);
        // SAFETY: plain calls on a live interface; the string outlives them.
        unsafe {
            let now = self.policy.CurrentProfileTypes()?;
            for profile in PROFILES {
                // Asked one at a time: asked of all at once, Windows says yes when a single one lets it in.
                if now & profile.0 != 0
                    && self.policy.get_FirewallEnabled(profile)?.as_bool()
                    && (self.policy.get_BlockAllInboundTraffic(profile)?.as_bool()
                        || !self.policy.IsRuleGroupEnabled(profile.0, &group)?.as_bool())
                {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// Turns on the firewall's own rules for Remote Desktop, as Windows's switch does.
    pub(crate) fn let_remote_desktop_in(&self) -> Result<()> {
        // SAFETY: a plain call on a live interface; the string outlives it.
        unsafe {
            self.policy.EnableRuleGroup(
                NET_FW_PROFILE2_ALL.0,
                &BSTR::from(REMOTE_DESKTOP),
                VARIANT_TRUE,
            )
        }
    }
}

/// COM on this thread, until dropped.
struct Com {
    /// Ends on the thread it started on.
    _on_this_thread: PhantomData<*const ()>,
}

impl Com {
    fn start() -> Result<Self> {
        // SAFETY: nothing is asked of the caller; what it starts is ended once, in `drop`.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
        Ok(Self {
            _on_this_thread: PhantomData,
        })
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: this thread started COM in `start`, and what used it is gone.
        unsafe { CoUninitialize() };
    }
}
