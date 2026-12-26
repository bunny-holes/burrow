//! The architecture test. It checks the rules of `AGENTS.md` that Cargo can answer, and the rules of `design/UI.md`
//! that the source of `burrow-ui` can answer, on the real workspace, and shows that each rule bites on a fixture
//! workspace that breaks it.

mod rules;
mod ui_rules;
mod workspace;

use std::path::{Path, PathBuf};

use anyhow::Context as _;
use rules::{Rule, Violation};
use workspace::Workspace;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/architecture/fixtures")
        .join(name)
        .join("Cargo.toml")
}

fn check(manifest: &Path) -> anyhow::Result<Vec<Violation>> {
    let workspace = Workspace::read(manifest)
        .with_context(|| format!("reading the workspace at {}", manifest.display()))?;
    Ok(rules::check(&workspace))
}

fn report(violations: &[Violation]) -> String {
    let lines: Vec<String> = violations.iter().map(ToString::to_string).collect();
    lines.join("\n")
}

#[test]
fn the_workspace_keeps_every_rule() -> anyhow::Result<()> {
    let violations = check(&repo_root().join("Cargo.toml"))?;
    assert!(violations.is_empty(), "\n{}", report(&violations));
    Ok(())
}

#[test]
fn every_rule_bites_on_its_fixture() -> anyhow::Result<()> {
    for rule in Rule::ALL {
        let violations = check(&fixture(rule.name()))?;
        let broken: Vec<Rule> = violations.iter().map(|v| v.rule).collect();
        assert_eq!(broken, [rule], "\n{}", report(&violations));
    }
    Ok(())
}

#[test]
fn a_violation_names_the_line_that_breaks_the_rule() -> anyhow::Result<()> {
    let violations = check(&fixture(Rule::CrateDependencyForbidden.name()))?;
    assert_eq!(
        report(&violations),
        "✗ CRATE_DEPENDENCY_FORBIDDEN crates/burrow-domain/Cargo.toml:8 — burrow-domain may not use burrow-app: \
         dependencies point inward only"
    );
    Ok(())
}

#[test]
fn a_rule_that_reads_no_manifest_fails() -> anyhow::Result<()> {
    let violations = check(&fixture("READ_NO_MANIFEST"))?;
    let broken: Vec<Rule> = violations.iter().map(|v| v.rule).collect();
    assert_eq!(
        broken,
        [Rule::ExternalCrateUnlisted],
        "\n{}",
        report(&violations)
    );
    assert!(
        violations[0].message.contains("read no manifest"),
        "\n{}",
        report(&violations)
    );
    Ok(())
}

#[test]
fn a_ui_violation_names_the_file_and_line() -> anyhow::Result<()> {
    let violations = check(&fixture(Rule::CoreInView.name()))?;
    assert_eq!(
        report(&violations),
        "✗ CORE_IN_VIEW crates/burrow-ui/src/pages/desk/ui/shelf_view.rs:2 — a View draws from plain values: \
         `burrow_app` belongs in its Screen"
    );
    Ok(())
}

#[test]
fn a_ui_rule_that_reads_no_file_fails() -> anyhow::Result<()> {
    let violations = check(&fixture("READ_NO_VIEW"))?;
    let broken: Vec<Rule> = violations.iter().map(|v| v.rule).collect();
    assert_eq!(broken, [Rule::CoreInView], "\n{}", report(&violations));
    assert!(
        violations[0].message.contains("read no file"),
        "\n{}",
        report(&violations)
    );
    Ok(())
}

#[test]
fn gpui_of_its_own_fails_and_gpui_through_saseon_passes() -> anyhow::Result<()> {
    let violations = check(&fixture(Rule::GpuiOutsideSaseon.name()))?;
    assert_eq!(
        report(&violations),
        "✗ GPUI_OUTSIDE_SASEON crates/burrow-ui/Cargo.toml:9 — burrow-ui depends on gpui: reach GPUI through saseon, \
         which re-exports it"
    );
    Ok(())
}

/// Each fixture has a View that keeps the rule in `passes` and breaks it in `fails`.
#[test]
fn a_look_a_drawing_and_a_control_made_by_hand_fail_and_saseons_pass() -> anyhow::Result<()> {
    let of_view = |rule: Rule| -> anyhow::Result<String> {
        let violations = check(&fixture(rule.name()))?;
        Ok(report(&violations).replace("crates/burrow-ui/src/pages/desk/ui/shelf_view.rs", "view"))
    };
    assert_eq!(
        of_view(Rule::LookOutsideSaseon)?,
        "✗ LOOK_OUTSIDE_SASEON view:11 — `text_size` gives a look by a value: use saseon's part, or its named look \
         (saseon::ThemeStyled)"
    );
    assert_eq!(
        of_view(Rule::DrawingOutsideSaseon)?,
        "✗ DRAWING_OUTSIDE_SASEON view:6 — `svg` draws by hand: only shared/logo.rs does, the rest is saseon's"
    );
    assert_eq!(
        of_view(Rule::ControlOutsideSaseon)?,
        "✗ CONTROL_OUTSIDE_SASEON view:9 — `Button` makes a control by hand: use saseon's, or make it there first"
    );
    Ok(())
}

#[test]
fn a_window_framed_by_hand_fails_and_one_saseon_opens_passes() -> anyhow::Result<()> {
    let violations = check(&fixture(Rule::WindowFrameOutsideSaseon.name()))?;
    assert_eq!(
        report(&violations),
        "✗ WINDOW_FRAME_OUTSIDE_SASEON crates/burrow-ui/src/app/window.rs:7 — `WindowDecorations` sets up the window's \
         frame: open the window with saseon::open_window, which takes the system frame off"
    );
    Ok(())
}
