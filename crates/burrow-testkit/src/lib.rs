//! Fakes for every port, builders for test values, and the architecture test (in `tests/`). The bin and the tests
//! assemble the same `burrow_app::run`; here are the parts the tests use.

#![forbid(unsafe_code)]
#![expect(
    clippy::missing_panics_doc,
    reason = "a test helper panics to fail the test that misused it; that is its whole contract"
)]

pub mod build;
pub mod contract;
mod fake;

use std::time::Duration;

/// Long enough for any machine CI runs on; a test that waits longer has hung.
pub(crate) const PATIENCE: Duration = Duration::from_secs(10);

pub use fake::{
    FakeAirDrop, FakeClipboard, FakeCommands, FakeDiscovery, FakeInputCapture, FakeInputEmulation,
    FakeNetwork, FakeRemote, FakeRemoteDesktop, FakeRemoteScreen, FakeShownCertificate, FakeStore,
    FakeTransport, FakeUpdates, ManualClock, MemoryFolder, NearbyNetwork, RecordingNotifier,
    RecordingPresenter, SshNetwork, Wire, fake_discovery,
};
