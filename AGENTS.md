# Overview

 - You are not allowed to make or edit Pull Requests, Issues or any comments on the upstream Deskflow repository (https://github.com/deskflow/deskflow).
 - This rule doesn't cover Burrow's own repository (https://github.com/bunny-holes/burrow).

# Branches

 - Burrow 2.0 is a new Rust app, built on the `next` branch. It shares no code, protocol or licence with Deskflow. New work goes there unless the user says otherwise.
 - `main` holds Burrow 1.x, the Deskflow fork (GPL-2.0-only). It gets no more changes. Its releases and `v1.*` tags stay, so their source remains available. `next` becomes `main` when 2.0.0 is released.
 - Previews are tagged `v2.0.0-next.N` and released as pre-releases that never become the latest, so the install commands, winget and Homebrew keep giving the stable version.

# Burrow 2.0: how to build it

Read `design/ARCHITECTURE.md` (the reasons, the research and its sources) and `design/PLAN.md` (what the app must do) before writing 2.0 code. The look and behaviour are specified by the Svelte draft in `design/`; its browser tests are the spec for "nothing moves". `design/gpui/` is the proof that GPUI can draw it.

## Shape: one app, hexagons inside

- One binary and one process, a modular monolith: the window, the tray and the core run together. A `--headless` mode runs the same binary without a window. The only other process planned is a small Windows service for the sign-in and UAC screens, later.
- A Cargo workspace at the repo root. `design/gpui` stays a prototype outside it.

  | Crate | Role | Depends on |
  |---|---|---|
  | `burrow-domain` | Desk, shelf, computers, layout rev, control, screen edges, notice rules. No I/O, clock, randomness, async runtime or GPUI. Time and ids are arguments. | std, serde |
  | `burrow-app` | `State`, `Msg`, `update(&mut State, Msg) -> Vec<Effect>`, and the port traits. Every decision lives here, as pure code. | domain |
  | `burrow-ui` | GPUI views and the tray. Renders state snapshots and sends `Msg`. | app, gpui |
  | `burrow-net` | `Transport`: quinn + rustls, the wire protocol, fingerprints. | app |
  | `burrow-discovery` | `Discovery`: mdns-sd. | app |
  | `burrow-input` | `InputCapture` and `InputEmulation`: lan-mouse's crates plus our own fixes per OS. | app |
  | `burrow-clipboard` | `Clipboard`: arboard. | app |
  | `burrow-store` | `Store`: toml_edit + etcetera. | app |
  | `burrow-testkit` | A fake for every port, builders, and one contract test suite per port. | app, domain |
  | `burrow` (bin) | Composition root: picks adapters, wires them, runs. No logic. | all |

- Dependencies point inward only: domain ← app ← adapters and ui ← bin. Cargo enforces it: a crate cannot import what it does not depend on.
- An effect runner calls the ports and feeds their results back as `Msg`. Adapters translate; a decision found in an adapter moves into `burrow-app`.
- Ports are small and named after what the app needs (`Transport::send_pointer`), never after the mechanism.
- Two loops, joined by channels. The core loop runs on tokio threads and owns input routing and the network, so the pointer never waits for rendering. The UI loop is GPUI's: it renders snapshots and sends `Msg`. No tokio types in port signatures.
- The domain is symmetric from the start (`PLAN.md` §0): no server, no client.
- Grow the app in working slices, each wired into the real app: 1. discovery, 2. connection, 3. mouse and keyboard, 4. clipboard. The first preview comes after 4. Fakes are for tests, not for a separate UI-only phase.

## Clean code

- Use the glossary of the design: desk, shelf, computer, this computer, in control, notice, toast, layout rev. The same words in types, functions, tests and UI.
- Small modules and functions; comments say why, not what.
- Errors: `thiserror` in libraries, `anyhow` only in the binary and tests. No `unwrap`/`expect` outside tests unless the invariant is stated in a comment.
- `unsafe` only in adapters that call OS APIs, each block with a `// SAFETY:` comment.
- Workspace lints in the root `Cargo.toml`: deny `dbg_macro`, `todo`, `print_stdout`, `redundant_clone`; `clippy::pedantic` warns with a short allow-list. CI runs `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings`.

## Tests: spend them where they are cheap

- Most tests are plain `#[test]` and proptest on `burrow-domain` and `burrow-app`, with fakes from `burrow-testkit`. They run in milliseconds with no GPUI, I/O or sleeping.
- Each port has one contract suite in `burrow-testkit`, run against its fake and its real adapter. Real adapters that need an OS or a network run behind `#[ignore]`, in CI.
- `Transport` has an in-memory fake, so two or three computers run together in one test process.
- The wire protocol and the settings file get insta snapshots.
- UI tests use `#[gpui::test]`, `TestAppContext` and `VisualTestContext`: a click sends the right `Msg`, state shows as the right text and accessible name, and `debug_bounds` shows that nothing moves (port the Svelte "nothing moves" tests). Pixel checks are a few `HeadlessAppContext` screenshots of key screens, updated on purpose.
- End-to-end runs on two real computers happen only before a preview tag.
- Don't mock our own code with mockall when a fake is simpler; don't test GPUI itself; don't sleep: use the fake `Clock` and GPUI's deterministic scheduler.
- Tools: cargo-nextest, proptest, insta, cargo-llvm-cov, cargo-mutants (on the domain, now and then), criterion for the input hot path.

## Rust ecosystem: use it, and check GitHub first

- Before writing something, look for a maintained crate. Judge it on GitHub (last commit, open issues, licence, who depends on it), not only on crates.io. Record each pick with version, date and reason in `design/ARCHITECTURE.md` §5.
- Current picks: GPUI, tray-icon (+ ksni on Linux), GPUI `show_system_notification`; tokio + quinn with `rustls-aws-lc-rs` (post-quantum X25519MLKEM768 by default) and rcgen; mdns-sd; arboard; lan-mouse's `input-capture` and `input-emulation`, with objc2-core-graphics, windows, ashpd + reis, x11rb and evdev for what they lack; serde + toml_edit + etcetera; tracing.
- Avoid: bincode (unmaintained, RUSTSEC-2025-0141), rdev and rdevin (unmaintained), directories (archived), the ring TLS provider (no post-quantum key exchange), enigo beyond prototypes.
- Release profile like Zed's: `lto = "thin"`, `codegen-units = 1`, `debug = "limited"`. Measure before optimising; keep the input hot path free of allocations.
- Reference projects: lan-mouse (GPL-3.0-or-later; reuse with its notices), oink (GPL-3.0-only; see Licences), rkvm, mykvm, zerog and esparrier (MIT; reuse with their notices).

## GPUI

- GitHub main is far ahead of crates.io (`gpui` 0.2.2 from October 2025; `gpui_platform` is not published). Depend on `zed-industries/zed` by full commit SHA in `[workspace.dependencies]` and commit `Cargo.lock`.
- Don't mix the Zed git pin with `gpui-pre` or gpui-kit: they bring a second, incompatible `gpui`.
- Bump the pin every 2–4 weeks in its own commit: read `git log OLD..NEW -- crates/gpui crates/gpui_platform crates/gpui_macos crates/gpui_windows crates/gpui_linux crates/gpui_wgpu`, build on macOS, Windows and Linux, run the tests, and check the prototype still looks right.
- `gpui_platform` needs the features `font-kit`, `wayland` and `x11`; without them macOS draws no text and Linux has no backend.
- Known gaps: macOS always gives windows a titled frame (`design/gpui/src/chrome.rs` resets the style mask); no letter-spacing and no transforms on divs (write a custom element if needed); no pointer hiding (`burrow-input` hides it at OS level); no tray (tray-icon); windows in the background get no animation frames.
- Watch zed-industries/zed discussion #55271 and zed-industries/gpui for official weekly crates.io releases. When they start, move to exact `=x.y.z` pins and look at gpui-kit again.

## Licences

- Burrow 2.0 is GPL-3.0-or-later. `REUSE.toml` records every file's licence; `reuse lint` must pass.
- Dependencies must be compatible with GPL-3.0: MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0, Unicode, GPL-3.0-or-later. Fonts may be OFL-1.1. cargo-deny enforces the list in CI.
- Never copy code from Deskflow or from Burrow 1.x (GPL-2.0-only, still in this repo's history). Write from `design/` and `PLAN.md`.
- Ask before copying GPL-3.0-only code (such as oink): it would take away the "or later".
