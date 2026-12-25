//! Where the shells of this computer look for programs: `Path` of the system's environment, in the registry.

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
};
use windows::core::w;
use windows_registry::{Key, LOCAL_MACHINE, Result, Value};

use crate::search_path::{with, without};

const ENVIRONMENT: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";
const PATH: &str = "Path";

/// How long one window may take to hear that the environment changed.
const HEAR_WITHIN_MS: u32 = 1000;

/// Has the shells look in `folder` too, those opened from now on.
pub(super) fn add(folder: &str) -> Result<()> {
    change(&environment()?, |path| with(path, folder)).map(tell_if)
}

pub(super) fn remove(folder: &str) -> Result<()> {
    change(&environment()?, |path| without(path, folder)).map(tell_if)
}

fn environment() -> Result<Key> {
    LOCAL_MACHINE.options().read().write().open(ENVIRONMENT)
}

/// Changes `Path` as `how` says, and says whether it did. It keeps its type: the one that is usual there holds names
/// such as `%SystemRoot%`, which Windows fills in when it is read.
fn change(environment: &Key, how: impl FnOnce(&str) -> Option<String>) -> Result<bool> {
    let there = environment.get_value(PATH)?;
    let ty = there.ty();
    let Some(path) = how(&String::try_from(there)?) else {
        return Ok(false);
    };
    let mut value = Value::from(path.as_str());
    value.set_ty(ty);
    environment.set_value(PATH, &value)?;
    Ok(true)
}

/// Tells the windows that are open, Explorer's among them, which hands its environment to the terminals it starts.
fn tell_if(changed: bool) {
    if !changed {
        return;
    }
    // SAFETY: the text ends with a nul and lives as long as the program; each window has only so long to answer.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!("Environment").as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            HEAR_WITHIN_MS,
            None,
        );
    }
}

#[cfg(test)]
mod tests {
    use windows_registry::{CURRENT_USER, Type};

    use super::*;

    #[test]
    fn the_path_changes_and_keeps_its_type() {
        let name = format!(r"Software\Burrow test {}", std::process::id());
        // Volatile, so not even a test that is ended leaves it past a restart.
        let key = CURRENT_USER
            .options()
            .read()
            .write()
            .create()
            .volatile()
            .open(&name)
            .expect("a key of the test's own");
        key.set_expand_string(PATH, r"%SystemRoot%\system32")
            .expect("a path to start with");

        let added = change(&key, |path| with(path, r"C:\Program Files\Burrow"));
        let after_adding = key.get_value(PATH);
        let again = change(&key, |path| with(path, r"C:\Program Files\Burrow"));
        let removed = change(&key, |path| without(path, r"C:\Program Files\Burrow"));
        let after_removing = key.get_value(PATH);

        CURRENT_USER.remove_tree(&name).expect("it is gone again");
        assert_eq!(added, Ok(true));
        let after_adding = after_adding.expect("it is there");
        assert_eq!(after_adding.ty(), Type::ExpandString);
        assert_eq!(
            String::try_from(after_adding).as_deref(),
            Ok(r"%SystemRoot%\system32;C:\Program Files\Burrow")
        );
        assert_eq!(again, Ok(false));
        assert_eq!(removed, Ok(true));
        assert_eq!(
            String::try_from(after_removing.expect("it is there")).as_deref(),
            Ok(r"%SystemRoot%\system32")
        );
    }
}
