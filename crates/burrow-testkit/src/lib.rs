//! Fakes for every port, builders for test values, and the architecture test (in `tests/`). The bin and the tests
//! assemble the same `burrow_app::run`; here are the parts the tests use.

#![forbid(unsafe_code)]
#![expect(
    clippy::missing_panics_doc,
    reason = "a test helper panics to fail the test that misused it; that is its whole contract"
)]

pub mod build;
mod fake;

pub use fake::{
    FakeDiscovery, ManualClock, NearbyNetwork, RecordingNotifier, RecordingPresenter,
    fake_discovery,
};
