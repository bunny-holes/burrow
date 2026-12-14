use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::process::Command;

use core_foundation::base::{CFType, TCFType};
use core_foundation::string::CFString;
use core_foundation_sys::preferences::{CFPreferencesAppSynchronize, CFPreferencesCopyAppValue};
use system_configuration::network_configuration::{SCNetworkInterfaceType, get_interfaces};

pub(super) fn discoverable() -> bool {
    let domain = CFString::new("com.apple.sharingd");
    let key = CFString::new("DiscoverableMode");
    #[expect(
        unsafe_code,
        reason = "Core Foundation preferences have no safe wrapper"
    )]
    // SAFETY: Both strings are live CFStrings. Copy returns an owned CF object or null.
    let value = unsafe {
        if CFPreferencesAppSynchronize(domain.as_concrete_TypeRef()) == 0 {
            return false;
        }
        let value =
            CFPreferencesCopyAppValue(key.as_concrete_TypeRef(), domain.as_concrete_TypeRef());
        if value.is_null() {
            // A missing preference does not establish that AirDrop is on.
            return false;
        }
        CFType::wrap_under_create_rule(value)
    };
    value
        .downcast::<CFString>()
        .is_some_and(|mode| mode != CFString::new("Off"))
}

pub(super) fn any_over_wifi(paths: impl Iterator<Item = (Option<IpAddr>, SocketAddr)>) -> bool {
    let Ok(addresses) = if_addrs::get_if_addrs() else {
        return false;
    };
    let interfaces = get_interfaces();
    let wifi: Vec<_> = interfaces
        .iter()
        .filter(|interface| {
            matches!(
                interface.interface_type(),
                Some(SCNetworkInterfaceType::IEEE80211)
            )
        })
        .filter_map(|interface| interface.bsd_name().map(|name| name.to_string()))
        .collect();
    paths
        .filter_map(|(local, peer)| local.or_else(|| route_source(peer)))
        .any(|local| {
            let mut matching = addresses
                .iter()
                .filter(|address| address.ip().to_canonical() == local.to_canonical());
            matching.next().is_some_and(|first| {
                wifi.contains(&first.name) && matching.all(|other| other.name == first.name)
            })
        })
}

fn route_source(peer: SocketAddr) -> Option<IpAddr> {
    // Dialed QUIC connections have no local IP in Quinn. A connected UDP socket
    // asks the kernel for the source address along the route without sending a packet.
    let wildcard = if peer.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let socket = UdpSocket::bind(wildcard).ok()?;
    socket.connect(peer).ok()?;
    Some(socket.local_addr().ok()?.ip())
}

pub(super) fn open_settings() {
    if let Err(error) = Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.AirDrop-Handoff-Settings.extension")
        .status()
    {
        tracing::warn!("could not open AirDrop & Handoff settings: {error}");
    }
}
