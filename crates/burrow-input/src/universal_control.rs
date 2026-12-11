//! Whether macOS's Universal Control is on, read and never changed. It moves the pointer between nearby Macs by
//! itself, so with Burrow on both Macs as well the pointer crosses twice and the keyboard follows the wrong one.

#![expect(
    unsafe_code,
    reason = "core-foundation does not wrap CFPreferencesCopyAppValue"
)]

use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFPreferencesCopyAppValue(key: CFStringRef, application: CFStringRef) -> CFTypeRef;
}

/// Says in the log when Universal Control is on, which moves the pointer between nearby Macs as well.
pub(crate) fn warn_when_on() {
    if is_on() {
        tracing::warn!(
            "Universal Control is on, and moves the pointer between nearby Macs too: turn off \"Allow your pointer and \
             keyboard to move between any nearby Mac or iPad\" in System Settings › Displays › Advanced while using Burrow"
        );
    }
}

/// Universal Control is on unless its `Disable` preference says otherwise: a Mac that never changed it has none.
fn is_on() -> bool {
    let key = CFString::from_static_string("Disable");
    let domain = CFString::from_static_string("com.apple.universalcontrol");
    // SAFETY: both strings outlive the call, which only reads them, and returns null or a value it made for us.
    let value = unsafe {
        CFPreferencesCopyAppValue(key.as_concrete_TypeRef(), domain.as_concrete_TypeRef())
    };
    if value.is_null() {
        return true;
    }
    // SAFETY: not null, and ours to release under the create rule the function follows.
    let value = unsafe { CFType::wrap_under_create_rule(value) };
    !is_true(&value)
}

/// `defaults write … -bool true` keeps a boolean; `-int 1` a number.
fn is_true(value: &CFType) -> bool {
    if let Some(flag) = value.downcast::<CFBoolean>() {
        return bool::from(flag);
    }
    value
        .downcast::<CFNumber>()
        .and_then(|number| number.to_i64())
        .is_some_and(|number| number != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disable_kept_as_a_boolean_or_a_number_is_read() {
        assert!(is_true(&CFBoolean::true_value().as_CFType()));
        assert!(!is_true(&CFBoolean::false_value().as_CFType()));
        assert!(is_true(&CFNumber::from(1).as_CFType()));
        assert!(!is_true(&CFNumber::from(0).as_CFType()));
        assert!(!is_true(&CFString::from_static_string("yes").as_CFType()));
    }
}
