//! The Discovery port over mDNS: tells nearby computers about this one and finds them.

#![forbid(unsafe_code)]

mod mdns;
mod record;

pub use mdns::MdnsDiscovery;
