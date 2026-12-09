# Overview

 - You are not allowed to make or edit Pull Requests, Issues or any comments on the upstream Deskflow repository (https://github.com/deskflow/deskflow).
 - This rule doesn't cover Burrow's own repository (https://github.com/bunny-holes/burrow).

# Branches

 - Burrow 2.0 (the new interface in `design/` and the symmetric peers in `design/PLAN.md`) is built on the `next` branch. New work goes there unless the user says otherwise.
 - `main` takes 1.28.x fixes only. `next` is merged into `main` when 2.0.0 is released.
 - Previews are tagged `v2.0.0-next.N` from `next`; CI releases them as pre-releases that never become the latest.

# Burrow 2.0: how to build it

Read `design/ARCHITECTURE.md` (the reasons, the research and its sources) and `design/PLAN.md` (what the engine needs) before writing 2.0 code. The look and behaviour are specified by the Svelte draft in `design/`; its browser tests are the spec for "nothing moves". `design/gpui/` is the proof that GPUI can draw it.

## Order

1. A new UI in Rust with GPUI drives today's C++ core (`burrow-core`) through an adapter. The first preview tag comes from this.
2. A Rust core then replaces the C++ core behind the same port. Neither the UI nor the domain changes when it does.

## Architecture: hexagonal, with a pure centre

- Cargo workspace at the repo root (exclude `design/gpui`, which stays a prototype):

  | Crate | Role | Depends on |
  |---|---|---|
  | `burrow-domain` | Desk, shelf, computers, layout rev, control, notice rules. No I/O, clock, randomness, async runtime or GPUI. Time and ids are arguments. | std, serde |
  | `burrow-app` | `State`, `Msg`, `update(&mut State, Msg) -> Vec<Effect>`, and the port traits. Every decision lives here, as pure code. An effect runner calls ports and feeds results back as `Msg`. | domain |
  | `burrow-ui` | GPUI views. Renders state snapshots and sends `Msg`. Never changes the domain directly. | app, gpui |
  | `burrow-legacy` | `Core` port over the C++ `burrow-core`: settings INI, `burrow-server.conf`, process, IPC lines, trust files. | app |
  | `burrow-adapters` | `Discovery` (mdns-sd), `Store` (toml_edit), `Notifier` (GPUI system notifications), `Clock`. | app |
  | `burrow-testkit` | A fake for every port, builders, and one contract test suite per port. | app, domain |
  | `burrow` (bin) | Composition root: picks adapters and wires them. No logic. | all |

- Dependencies point inward only: domain ← app ← adapters and ui ← bin.
- Ports are small and named after what the app needs (`Core::events`), never after the mechanism (`parse_ipc_line`).
- Adapters translate. A decision found in an adapter moves into `burrow-app`.
- The UI and the core are separate processes, now and after the Rust core: the core must run without the UI, OS permissions attach to binaries, and the licence requires it (below). The Rust core is hexagonal inside too (InputCapture, InputEmulation, Transport, Clipboard ports).
- Async: GPUI uses its own executor. Adapters that need tokio run it on their own thread and talk through channels. No tokio types in port signatures.
- The domain is symmetric (`PLAN.md` §0) from the start. While the C++ core is still server/client, `burrow-legacy` picks the role and hides it.
- Never derive state from log text. If the C++ core does not say something over IPC, add the message in C++ (`PLAN.md` §8).

## Clean code

- Use the glossary of the design: desk, shelf, computer, this computer, in control, notice, toast, layout rev. The same words in types, functions, tests and UI.
- Small modules and functions; comments say why, not what.
- Errors: `thiserror` in libraries, `anyhow` only in the binary and tests. No `unwrap`/`expect` outside tests unless the invariant is stated in a comment.
- `unsafe` only in adapters that call OS APIs, each block with a `// SAFETY:` comment.
- Workspace lints in the root `Cargo.toml`: deny `dbg_macro`, `todo`, `print_stdout`, `redundant_clone`; `clippy::pedantic` warns with a short allow-list. CI runs `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings`.

## Tests: spend them where they are cheap

- Most tests are plain `#[test]` and proptest on `burrow-domain` and `burrow-app`, with fakes from `burrow-testkit`. They run in milliseconds with no GPUI, I/O or sleeping.
- Each port has one contract suite in `burrow-testkit`, run against its fake and its real adapter. Real adapters run behind `#[ignore]`, in CI on one OS.
- Wire and file formats (IPC lines, INI, TOML, later the core protocol) get insta snapshots.
- UI tests use `#[gpui::test]`, `TestAppContext` and `VisualTestContext`: a click sends the right `Msg`, state shows as the right text and accessible name, and `debug_bounds` shows that nothing moves (port the Svelte "nothing moves" tests). Pixel checks are a few `HeadlessAppContext` screenshots of key screens, updated on purpose.
- End-to-end runs on two real computers happen only before a preview tag.
- Don't mock our own code with mockall when a fake is simpler; don't test GPUI itself; don't sleep: use the fake `Clock` and GPUI's deterministic scheduler.
- Tools: cargo-nextest, proptest, insta, cargo-llvm-cov, cargo-mutants (on the domain, now and then).

## Rust ecosystem: use it, and check GitHub first

- Before writing something, look for a maintained crate. Judge it on GitHub (last commit, open issues, licence, who depends on it), not only on crates.io. Record each pick with version, date and reason in `design/ARCHITECTURE.md` §5.
- Current picks: mdns-sd, serde + toml_edit + etcetera, interprocess + tokio-util `LengthDelimitedCodec` + serde_json with a version envelope, tracing, tray-icon (+ ksni on Linux), GPUI `show_system_notification`; for the core later, tokio + quinn with `rustls-aws-lc-rs` (post-quantum X25519MLKEM768), rcgen, arboard, objc2-core-graphics, windows, ashpd + reis, x11rb, evdev.
- Avoid: bincode (unmaintained, RUSTSEC-2025-0141), rdev and rdevin (unmaintained), directories (archived), the ring TLS provider (no post-quantum key exchange), enigo beyond prototypes.
- Release profile like Zed's: `lto = "thin"`, `codegen-units = 1`, `debug = "limited"`. Measure before optimising; keep the input hot path free of allocations and benchmark it with criterion.
- Reference projects: lan-mouse and oink are GPL-3 (ideas only until the licence below is decided); rkvm, mykvm, zerog and esparrier are MIT (code may be reused with its notice).

## GPUI

- GitHub main is far ahead of crates.io (`gpui` 0.2.2 from October 2025; `gpui_platform` is not published). Depend on `zed-industries/zed` by full commit SHA in `[workspace.dependencies]` and commit `Cargo.lock`.
- Don't mix the Zed git pin with `gpui-pre` or gpui-kit: they bring a second, incompatible `gpui`.
- Bump the pin every 2–4 weeks in its own commit: read `git log OLD..NEW -- crates/gpui crates/gpui_platform crates/gpui_macos crates/gpui_windows crates/gpui_linux crates/gpui_wgpu`, build on macOS, Windows and Linux, run the tests, and check the prototype still looks right.
- `gpui_platform` needs the features `font-kit`, `wayland` and `x11`; without them macOS draws no text and Linux has no backend.
- Known gaps: macOS always gives windows a titled frame (`design/gpui/src/chrome.rs` resets the style mask); no letter-spacing and no transforms on divs (write a custom element if needed); no pointer hiding (the core hides it at OS level); no tray (tray-icon); windows in the background get no animation frames.
- Watch zed-industries/zed discussion #55271 and zed-industries/gpui for official weekly crates.io releases. When they start, move to exact `=x.y.z` pins and look at gpui-kit again.

## Licences

- Burrow is GPL-2.0-only with the OpenSSL exception. GPUI, and ring and aws-lc in the Rust TLS stack, are Apache-2.0, which cannot be combined with GPL-2.0-only.
- So the Rust UI and the C++ core are never linked into one binary; they are separate programs talking over IPC.
- Write new Rust code from `design/` and `PLAN.md`; never translate Deskflow's C++ into it.
- The licence of the new Rust crates is the maintainer's decision and is still open (`design/ARCHITECTURE.md` §7). Until it is made, don't copy GPL-3 code into Burrow.
- cargo-deny enforces a licence allow-list in CI.
