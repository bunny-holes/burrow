//! The login session and the displays belong to this Mac. A network connection can outlive both.

#![expect(
    unsafe_code,
    reason = "read the console session and declare local display activity through macOS"
)]

use burrow_app::port::input_capture::Screen;
use core_foundation::base::{CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::string::{CFString, CFStringRef};
use core_graphics::display::CGDisplay;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGSessionCopyCurrentDictionary() -> CFDictionaryRef;
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPMAssertionDeclareUserActivity(name: CFStringRef, user: u32, id: *mut u32) -> i32;
}

/// The user is in front of the physical display, using the keyboard on the same desk.
/// `IOKit` expires the assertion on its own and asks for its last id on the next call.
#[derive(Default)]
pub(crate) struct Activity(u32);

impl Activity {
    pub(crate) fn declare(&mut self) -> bool {
        const LOCAL: u32 = 0; // kIOPMUserActiveLocal
        let reason = CFString::from_static_string("Burrow shared keyboard and mouse");
        // SAFETY: the name lives through the call. The in/out id is initially kIOPMNullAssertionID.
        let result = unsafe {
            IOPMAssertionDeclareUserActivity(reason.as_concrete_TypeRef(), LOCAL, &raw mut self.0)
        };
        if result != 0 {
            tracing::warn!(result, "macOS declined display activity");
        }
        result == 0
    }
}

type Session = CFDictionary<CFString, CFType>;

pub(crate) fn current() -> Screen {
    // SAFETY: no arguments. A null result means there is no readable GUI session.
    let session = unsafe { CGSessionCopyCurrentDictionary() };
    if session.is_null() {
        return Screen::Unknown;
    }
    // SAFETY: the Copy rule transfers ownership of a dictionary of CF objects with string keys.
    let session = unsafe { Session::wrap_under_create_rule(session) };
    let Some(locked) = console_locked(&session) else {
        return Screen::Unknown;
    };
    let Ok(displays) = CGDisplay::active_displays() else {
        return Screen::Unknown;
    };
    display_state(
        locked,
        displays
            .into_iter()
            .map(|id| CGDisplay::new(id).is_asleep()),
    )
}

fn display_state(locked: bool, mut asleep: impl Iterator<Item = bool>) -> Screen {
    if !asleep.any(|sleeping| !sleeping) {
        Screen::Asleep
    } else if locked {
        Screen::Locked
    } else {
        Screen::Ready
    }
}

const CONSOLE: &str = "kCGSSessionOnConsoleKey";
const LOGGED_IN: &str = "kCGSessionLoginDoneKey";
// WindowServer omits this key in an unlocked session. It is not a public CGSession constant.
const LOCKED: &str = "CGSSessionScreenIsLocked";

fn console_locked(session: &Session) -> Option<bool> {
    let flag = |key, absent| {
        session
            .find(CFString::from_static_string(key))
            .map_or(absent, |value| {
                value.downcast::<CFBoolean>().map(bool::from)
            })
    };
    if !flag(CONSOLE, None)? || !flag(LOGGED_IN, None)? {
        return None;
    }
    flag(LOCKED, Some(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs the local Mac console and reports user activity to IOKit"]
    fn macos_accepts_display_activity_from_this_session() {
        assert_ne!(current(), Screen::Unknown);
        let mut activity = Activity::default();
        assert!(activity.declare());
        assert!(
            activity.declare(),
            "the next request reuses the assertion id"
        );
    }

    #[test]
    fn an_awake_external_display_is_enough_even_with_the_lid_closed() {
        assert_eq!(display_state(true, [false].into_iter()), Screen::Locked);
        assert_eq!(
            display_state(false, [true, false].into_iter()),
            Screen::Ready
        );
        assert_eq!(
            display_state(true, [true, true].into_iter()),
            Screen::Asleep
        );
        assert_eq!(display_state(false, [].into_iter()), Screen::Asleep);
    }

    #[test]
    fn a_lock_is_distinct_from_losing_the_console() {
        let yes = CFBoolean::true_value().as_CFType();
        let no = CFBoolean::false_value().as_CFType();
        let console = CFString::from_static_string(CONSOLE);
        let login = CFString::from_static_string(LOGGED_IN);
        let lock = CFString::from_static_string(LOCKED);
        let mut pairs = vec![(console, yes.clone()), (login, yes.clone())];
        assert_eq!(
            console_locked(&Session::from_CFType_pairs(&pairs)),
            Some(false)
        );
        pairs.push((lock, yes));
        assert_eq!(
            console_locked(&Session::from_CFType_pairs(&pairs)),
            Some(true)
        );
        pairs[2].1 = CFString::from_static_string("unexpected").as_CFType();
        assert_eq!(console_locked(&Session::from_CFType_pairs(&pairs)), None);
        pairs[2].1 = no.clone();
        assert_eq!(
            console_locked(&Session::from_CFType_pairs(&pairs)),
            Some(false)
        );
        pairs[0].1 = no;
        assert_eq!(console_locked(&Session::from_CFType_pairs(&pairs)), None);
        assert_eq!(console_locked(&Session::from_CFType_pairs(&[])), None);
    }
}
