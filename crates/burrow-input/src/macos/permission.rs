//! Asking macOS for what the mouse and keyboard need. lan-mouse only checks, quietly, so the system's own windows that
//! lead to System Settings are opened here, once, when the input first starts.

#![expect(
    unsafe_code,
    reason = "Accessibility and Input Monitoring are asked through C functions of macOS no crate Burrow uses wraps"
)]

use core_foundation::base::TCFType;
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::string::CFString;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    safe fn CGPreflightListenEventAccess() -> bool;
    safe fn CGRequestListenEventAccess() -> bool;
    safe fn CGPreflightPostEventAccess() -> bool;
    safe fn CGRequestPostEventAccess() -> bool;
}

/// The key of `kAXTrustedCheckOptionPrompt`, which is a string constant with this value.
const PROMPT: &str = "AXTrustedCheckOptionPrompt";

/// Opens the system's window for each permission not given yet: Accessibility (to put input in), Input Monitoring (to
/// capture it), and posting events. Each returns at once; the user answers in System Settings, and the input is started
/// again until it can be.
pub(crate) fn ask_for_permissions() {
    let options =
        CFDictionary::from_CFType_pairs(&[(CFString::new(PROMPT), CFBoolean::true_value())]);
    // SAFETY: `options` is a CFDictionary that outlives the call, which only reads it.
    let accessibility = unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef()) };
    let input_monitoring = CGPreflightListenEventAccess() || CGRequestListenEventAccess();
    let posting = CGPreflightPostEventAccess() || CGRequestPostEventAccess();
    tracing::info!(
        accessibility,
        input_monitoring,
        posting,
        "asked macOS for the mouse and keyboard"
    );
}
