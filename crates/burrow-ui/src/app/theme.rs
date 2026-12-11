//! The scheme Burrow is drawn in: the only place that chooses it. saseon's `follow_look` switches light and dark with
//! the system.

use saseon::theme::Scheme;

/// saseon's own scheme, the colours Burrow's draft is drawn in.
pub(crate) const SCHEME: &Scheme = &Scheme::SASEON;

#[cfg(test)]
mod contrast;
