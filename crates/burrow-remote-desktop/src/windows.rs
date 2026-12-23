//! Reading the settings, and turning Remote Desktop on the way Windows's own switch does.

use burrow_domain::RemoteDesktopStatus;
use windows_registry::LOCAL_MACHINE;
use windows_service::service::{ServiceAccess, ServiceState};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

use crate::firewall::Firewall;
use crate::settings::Settings;

const EDITION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows NT\Terminal Services";
const SETTING: &str = r"SYSTEM\CurrentControlSet\Control\Terminal Server";
const LISTENER: &str = r"SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp";
/// 1 keeps every connection out, 0 lets them in; both the setting and the policy have it.
const DENY: &str = "fDenyTSConnections";
/// 1 when whoever connects signs in before a session starts (NLA).
const SIGN_IN_FIRST: &str = "UserAuthentication";
/// Remote Desktop Services, which takes the connections.
const SERVICE: &str = "TermService";

/// `HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND)`: a key or a value that is not there.
const NOT_FOUND: i32 = 0x8007_0002_u32.cast_signed();

#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    #[error("the registry: {0}")]
    Registry(#[source] windows::core::Error),
    #[error("the firewall: {0}")]
    Firewall(#[source] windows::core::Error),
    #[error("Remote Desktop's service: {}", os_error(.0))]
    Service(#[from] windows_service::Error),
}

/// `windows_service` says only that a call failed; the reason is inside.
fn os_error(error: &windows_service::Error) -> String {
    match error {
        windows_service::Error::Winapi(error) => error.to_string(),
        _ => error.to_string(),
    }
}

/// Whether this computer takes Remote Desktop connections now.
pub(crate) fn status() -> RemoteDesktopStatus {
    match read() {
        Ok(settings) => settings.status(),
        Err(error) => {
            tracing::warn!(%error, "whether Remote Desktop is on could not be read");
            RemoteDesktopStatus::Unreadable
        }
    }
}

/// Turns it on where it is off, and says what it is after. Anywhere else nothing is changed.
pub(crate) fn turn_on() -> RemoteDesktopStatus {
    let before = status();
    if before != RemoteDesktopStatus::Off {
        return before;
    }
    match switch_on() {
        Ok(()) => tracing::info!("Remote Desktop to this computer was turned on"),
        Err(error) => tracing::warn!(%error, "Remote Desktop could not be turned on"),
    }
    status()
}

fn read() -> Result<Settings, Error> {
    let edition = LOCAL_MACHINE
        .open(EDITION)
        .and_then(|key| key.get_string("EditionID"))
        .map_err(Error::Registry)?;
    Ok(Settings {
        edition,
        denied_by_policy: number(POLICY, DENY)?.map(|denied| denied != 0),
        // Windows keeps connections out until told otherwise.
        denied: number(SETTING, DENY)? != Some(0),
        firewall_open: Firewall::open()
            .and_then(|firewall| firewall.lets_remote_desktop_in())
            .map_err(Error::Firewall)?,
    })
}

/// Signing in first is set before anything is let in, and the connections are allowed last.
fn switch_on() -> Result<(), Error> {
    set_number(LISTENER, SIGN_IN_FIRST, 1)?;
    Firewall::open()
        .and_then(|firewall| firewall.let_remote_desktop_in())
        .map_err(Error::Firewall)?;
    set_number(SETTING, DENY, 0)?;
    start_service()
}

/// The number at `path`, or none when the key or the value is not there.
fn number(path: &str, name: &str) -> Result<Option<u32>, Error> {
    match LOCAL_MACHINE.open(path).and_then(|key| key.get_u32(name)) {
        Ok(number) => Ok(Some(number)),
        Err(error) if error.code().0 == NOT_FOUND => Ok(None),
        Err(error) => Err(Error::Registry(error)),
    }
}

fn set_number(path: &str, name: &str, number: u32) -> Result<(), Error> {
    LOCAL_MACHINE
        .options()
        .write()
        .open(path)
        .and_then(|key| key.set_u32(name, number))
        .map_err(Error::Registry)
}

/// Starts the service that takes the connections, when it does not run already.
fn start_service() -> Result<(), Error> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)?;
    let service =
        manager.open_service(SERVICE, ServiceAccess::QUERY_STATUS | ServiceAccess::START)?;
    if service.query_status()?.current_state == ServiceState::Stopped {
        service.start::<&str>(&[])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "reads this computer's own Remote Desktop settings"]
    fn this_computers_settings_can_be_read() {
        let settings = read().expect("the settings, the policy and the firewall can be read");

        assert!(!settings.edition.is_empty(), "{settings:?}");
    }

    /// Only where it is on already: there every step runs and none changes anything but signing in first, which stays
    /// required.
    #[test]
    #[ignore = "writes this computer's own Remote Desktop settings; needs an administrator, and Remote Desktop on"]
    fn turning_it_on_again_leaves_it_on() {
        assert_eq!(status(), RemoteDesktopStatus::On, "turn it on first");

        switch_on().expect("an administrator can turn it on");

        assert_eq!(status(), RemoteDesktopStatus::On);
        assert_eq!(number(LISTENER, SIGN_IN_FIRST).expect("read"), Some(1));
    }
}
