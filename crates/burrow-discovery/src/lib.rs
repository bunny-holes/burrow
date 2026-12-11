//! The Discovery port over mDNS: tells nearby computers about this one and finds them, through jeopseon's `discovery`
//! module.

#![forbid(unsafe_code)]

mod heard;
mod mdns;
mod record;

pub use mdns::MdnsDiscovery;
