//! `DiscoverableMode` of `com.apple.sharingd`, which System Settings and Control Center write: `Off`, `Contacts Only`
//! or `Everyone`. It lives in the user's own preferences for any host
//! (`~/Library/Preferences/com.apple.sharingd.plist`) and is read there alone: never from the global domain, which
//! `CFPreferencesCopyAppValue` would search as well. Never written.

#![expect(
    unsafe_code,
    reason = "core-foundation does not wrap CFPreferencesCopyValue or CFPreferencesSynchronize"
)]

use burrow_app::port::airdrop::Visibility;
use core_foundation::base::{CFType, TCFType};
use core_foundation::string::CFString;
use core_foundation_sys::preferences::{
    CFPreferencesCopyValue, CFPreferencesSynchronize, kCFPreferencesAnyHost,
    kCFPreferencesCurrentUser,
};

/// System Settings › General › `AirDrop` & Handoff.
pub(crate) const SETTINGS: &str =
    "x-apple.systempreferences:com.apple.AirDrop-Handoff-Settings.extension";

const DOMAIN: &str = "com.apple.sharingd";
const KEY: &str = "DiscoverableMode";

/// What the setting says now. Missing, unreadable or not text, it is `Hidden`.
pub(crate) fn read() -> Visibility {
    let domain = CFString::from_static_string(DOMAIN);
    let key = CFString::from_static_string(KEY);
    // SAFETY: both strings outlive the calls, which only read them; the scope names are Core Foundation's own
    // constants, there for the life of the process. Synchronizing drops what this process kept, so a change another
    // process wrote is seen. The copy is null or a value made for us.
    let value = unsafe {
        let user = kCFPreferencesCurrentUser;
        let host = kCFPreferencesAnyHost;
        if CFPreferencesSynchronize(domain.as_concrete_TypeRef(), user, host) == 0 {
            tracing::debug!(
                "AirDrop's preferences could not be synchronized, so it counts as hidden"
            );
            return Visibility::Hidden;
        }
        CFPreferencesCopyValue(
            key.as_concrete_TypeRef(),
            domain.as_concrete_TypeRef(),
            user,
            host,
        )
    };
    if value.is_null() {
        return Visibility::Hidden;
    }
    // SAFETY: not null, and ours to release under the create rule the copy follows.
    let value = unsafe { CFType::wrap_under_create_rule(value) };
    visibility(&value)
}

/// Any text but `Off` is a mode in which `AirDrop` looks for nearby devices.
fn visibility(mode: &CFType) -> Visibility {
    match mode.downcast::<CFString>() {
        Some(mode) if mode != CFString::from_static_string("Off") => Visibility::Discoverable,
        _ => Visibility::Hidden,
    }
}

#[cfg(test)]
mod tests {
    use core_foundation::boolean::CFBoolean;
    use core_foundation::number::CFNumber;

    use super::*;

    #[test]
    fn only_a_mode_other_than_off_is_discoverable() {
        let text = |mode: &'static str| CFString::from_static_string(mode).as_CFType();
        assert_eq!(visibility(&text("Off")), Visibility::Hidden);
        assert_eq!(visibility(&text("Contacts Only")), Visibility::Discoverable);
        assert_eq!(visibility(&text("Everyone")), Visibility::Discoverable);
        assert_eq!(
            visibility(&CFNumber::from(1).as_CFType()),
            Visibility::Hidden
        );
        assert_eq!(
            visibility(&CFBoolean::true_value().as_CFType()),
            Visibility::Hidden
        );
    }

    /// Reads this Mac's own setting, where `defaults` reads it: the user's preferences for any host.
    #[test]
    #[ignore = "reads this Mac's AirDrop setting"]
    fn the_setting_is_read_where_defaults_reads_it() {
        let defaults = std::process::Command::new("/usr/bin/defaults")
            .args(["read", DOMAIN, KEY])
            .output()
            .expect("defaults runs");
        let said = String::from_utf8_lossy(&defaults.stdout);
        let expected = if defaults.status.success() && said.trim() != "Off" {
            Visibility::Discoverable
        } else {
            Visibility::Hidden
        };
        assert_eq!(read(), expected);
    }
}
