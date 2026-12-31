//! The rules from `AGENTS.md` that the manifests can answer: which crate may use which, which outside crates the
//! domain and the core may use, that GPUI is reached through saseon, and that every crate takes the workspace lints. The
//! rules of `design/UI.md` that the source of `burrow-ui` can answer are in `ui_rules`.

use std::fmt;

use crate::ui_rules;
use crate::workspace::{Crate, Kind, Workspace};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Rule {
    CrateDependencyForbidden,
    ExternalCrateUnlisted,
    GpuiOutsideSaseon,
    LintsNotInherited,
    LayerImportUpward,
    CrossSliceImport,
    SegmentNotPrivate,
    CoreInView,
    RawColorLiteral,
    LookOutsideSaseon,
    DrawingOutsideSaseon,
    ControlOutsideSaseon,
    WindowFrameOutsideSaseon,
}

impl Rule {
    pub(crate) const ALL: [Self; 13] = [
        Self::CrateDependencyForbidden,
        Self::ExternalCrateUnlisted,
        Self::GpuiOutsideSaseon,
        Self::LintsNotInherited,
        Self::LayerImportUpward,
        Self::CrossSliceImport,
        Self::SegmentNotPrivate,
        Self::CoreInView,
        Self::RawColorLiteral,
        Self::LookOutsideSaseon,
        Self::DrawingOutsideSaseon,
        Self::ControlOutsideSaseon,
        Self::WindowFrameOutsideSaseon,
    ];

    /// What the rule reads, as the report names it when the rule found nothing to read.
    fn input(self) -> &'static str {
        match self {
            Self::CrateDependencyForbidden
            | Self::ExternalCrateUnlisted
            | Self::GpuiOutsideSaseon
            | Self::LintsNotInherited => "manifest",
            Self::LayerImportUpward
            | Self::CrossSliceImport
            | Self::SegmentNotPrivate
            | Self::CoreInView
            | Self::RawColorLiteral
            | Self::LookOutsideSaseon
            | Self::DrawingOutsideSaseon
            | Self::ControlOutsideSaseon
            | Self::WindowFrameOutsideSaseon => "file",
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::CrateDependencyForbidden => "CRATE_DEPENDENCY_FORBIDDEN",
            Self::ExternalCrateUnlisted => "EXTERNAL_CRATE_UNLISTED",
            Self::GpuiOutsideSaseon => "GPUI_OUTSIDE_SASEON",
            Self::LintsNotInherited => "LINTS_NOT_INHERITED",
            Self::LayerImportUpward => "LAYER_IMPORT_UPWARD",
            Self::CrossSliceImport => "CROSS_SLICE_IMPORT",
            Self::SegmentNotPrivate => "SEGMENT_NOT_PRIVATE",
            Self::CoreInView => "CORE_IN_VIEW",
            Self::RawColorLiteral => "RAW_COLOR_LITERAL",
            Self::LookOutsideSaseon => "LOOK_OUTSIDE_SASEON",
            Self::DrawingOutsideSaseon => "DRAWING_OUTSIDE_SASEON",
            Self::ControlOutsideSaseon => "CONTROL_OUTSIDE_SASEON",
            Self::WindowFrameOutsideSaseon => "WINDOW_FRAME_OUTSIDE_SASEON",
        }
    }
}

pub(crate) struct Violation {
    pub(crate) rule: Rule,
    pub(crate) path: String,
    pub(crate) line: usize,
    pub(crate) message: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "✗ {} {}:{} — {}",
            self.rule.name(),
            self.path,
            self.line,
            self.message
        )
    }
}

/// Which workspace crates a crate may use: its ring in `AGENTS.md`. Dependencies point inward only.
enum Ring {
    Uses(&'static [&'static str]),
    UsesAll,
}

const CORE: &[&str] = &["burrow-app", "burrow-domain"];

fn ring(name: &str) -> Option<Ring> {
    match name {
        // The entities use no crate of ours; the service supervises a process of the bin from outside, knowing nothing
        // of the core; the developer commands build and check the app from outside.
        "burrow-domain" | "burrow-service" | "xtask" => Some(Ring::Uses(&[])),
        "burrow-app" => Some(Ring::Uses(&["burrow-domain"])),
        "burrow-discovery"
        | "burrow-net"
        | "burrow-input"
        | "burrow-clipboard"
        | "burrow-updates"
        | "burrow-airdrop"
        | "burrow-commands"
        | "burrow-store"
        | "burrow-ui"
        | "burrow-pipe"
        | "burrow-network"
        | "burrow-rdp"
        | "burrow-remote-desktop"
        | "burrow-testkit" => Some(Ring::Uses(CORE)),
        "burrow" => Some(Ring::UsesAll),
        _ => None,
    }
}

/// The outside crates the two inner rings may use. Widening either is a decision about structure.
fn outside_crates(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "burrow-domain" => Some(&["serde", "thiserror"]),
        "burrow-app" => Some(&["serde", "thiserror", "tracing"]),
        _ => None,
    }
}

pub(crate) fn check(workspace: &Workspace) -> Vec<Violation> {
    let mut violations = Vec::new();
    let mut read = [0_usize; Rule::ALL.len()];
    for krate in &workspace.crates {
        read[Rule::CrateDependencyForbidden as usize] += 1;
        crate_dependencies(krate, &mut violations);
        if let Some(allowed) = outside_crates(&krate.name) {
            read[Rule::ExternalCrateUnlisted as usize] += 1;
            external_crates(krate, allowed, &mut violations);
        }
        read[Rule::GpuiOutsideSaseon as usize] += 1;
        gpui_crates(krate, &mut violations);
        read[Rule::LintsNotInherited as usize] += 1;
        if !krate.lints_inherited {
            violations.push(violation(
                Rule::LintsNotInherited,
                krate,
                krate.lints_line(),
                format!(
                    "{} does not take the workspace lints: add `[lints] workspace = true`",
                    krate.name
                ),
            ));
        }
    }
    ui_rules::check(&workspace.ui_sources, &mut read, &mut violations);
    for (rule, count) in Rule::ALL.into_iter().zip(read) {
        if count == 0 {
            violations.push(Violation {
                rule,
                path: "Cargo.toml".to_owned(),
                line: 1,
                message: format!("the rule read no {}, so it checked nothing", rule.input()),
            });
        }
    }
    violations
}

fn crate_dependencies(krate: &Crate, violations: &mut Vec<Violation>) {
    let Some(ring) = ring(&krate.name) else {
        violations.push(violation(
            Rule::CrateDependencyForbidden,
            krate,
            1,
            format!(
                "{} has no ring: give it one in AGENTS.md and in this test first",
                krate.name
            ),
        ));
        return;
    };
    for dependency in krate.dependencies.iter().filter(|d| d.internal) {
        let allowed = match ring {
            Ring::UsesAll => true,
            Ring::Uses(inner) => {
                inner.contains(&dependency.name.as_str())
                    || (dependency.kind == Kind::Dev && dependency.name == "burrow-testkit")
            }
        };
        if !allowed {
            violations.push(violation(
                Rule::CrateDependencyForbidden,
                krate,
                krate.line_of(dependency),
                format!(
                    "{} may not use {}: dependencies point inward only",
                    krate.name, dependency.name
                ),
            ));
        }
    }
}

fn external_crates(krate: &Crate, allowed: &[&str], violations: &mut Vec<Violation>) {
    for dependency in &krate.dependencies {
        if dependency.internal
            || dependency.kind == Kind::Dev
            || allowed.contains(&dependency.name.as_str())
        {
            continue;
        }
        violations.push(violation(
            Rule::ExternalCrateUnlisted,
            krate,
            krate.line_of(dependency),
            format!(
                "{} may use only {} from outside; widening that is the owner's decision",
                krate.name,
                allowed.join(", ")
            ),
        ));
    }
}

/// Whether the package is GPUI or a part of it: GPUI's own crates, its behaviour layer, saseon's re-export of it and
/// GPUI Kit's.
fn is_gpui(package: &str) -> bool {
    package == "saseon-gpui"
        || package == "gpui"
        || package.starts_with("gpui-")
        || package.starts_with("gpui_")
}

/// saseon decides which GPUI the app runs on and re-exports it whole, so no crate here depends on one.
fn gpui_crates(krate: &Crate, violations: &mut Vec<Violation>) {
    for dependency in krate.dependencies.iter().filter(|d| is_gpui(&d.name)) {
        violations.push(violation(
            Rule::GpuiOutsideSaseon,
            krate,
            krate.line_of(dependency),
            format!(
                "{} depends on {}: reach GPUI through saseon, which re-exports it",
                krate.name, dependency.name
            ),
        ));
    }
}

fn violation(rule: Rule, krate: &Crate, line: usize, message: String) -> Violation {
    Violation {
        rule,
        path: krate.manifest.clone(),
        line,
        message,
    }
}
