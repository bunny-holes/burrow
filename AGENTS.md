# Overview

 - You are not allowed to make or edit Pull Requests, Issues or any comments on the upstream Deskflow repository (https://github.com/deskflow/deskflow).
 - This rule doesn't cover Burrow's own repository (https://github.com/bunny-holes/burrow).

# Branches

 - Burrow 2.0 is a new Rust app, built on the `next` branch. It shares no code, protocol or licence with Deskflow. New work goes there unless the user says otherwise.
 - `main` holds Burrow 1.x, the Deskflow fork (GPL-2.0-only). It gets no more changes. Its releases and `v1.*` tags stay, so their source remains available. `next` becomes `main` when 2.0.0 is released.
 - Previews are tagged `v2.0.0-next.N` and released as pre-releases that never become the latest, so the install commands, winget and Homebrew keep giving the stable version.

# Burrow 2.0: four ideas

Burrow 2.0 is built on four ideas. Each one governs one part of the code and has a check that catches a break. When a choice is unclear, the idea that governs that part decides it.

| Idea | Governs | Checked by |
|---|---|---|
| Clean Architecture | Which crate may depend on which: rings that point inward | Cargo, and the architecture test |
| Hexagonal (ports and adapters) | How the core meets the world: ports in `burrow-app`, one adapter crate per mechanism | The port traits, and one contract suite per port |
| Feature-Sliced Design 2.1 | The module tree inside `burrow-ui` | Rust privacy, and the architecture test |
| Clean Code | Everything inside a module: names, functions, types, errors | rustfmt, clippy (pedantic), review |

Read `design/PLAN.md` (what the app must do) and `design/ARCHITECTURE.md` (why, and the research) before writing code. The Svelte draft in `design/` specifies the look and behaviour; its browser tests are the spec for "nothing moves". `design/gpui/` proved that GPUI can draw it.

## Clean Architecture: rings

One binary and one process, a modular monolith: the window, the tray and the core run together, and `--headless` runs the same binary without a window. The boundaries are crates and traits, not processes. The only other process planned is a small Windows service for the sign-in and UAC screens, later.

A Cargo workspace at the repo root, with the crates in `crates/`. `design/gpui` stays outside it.

| Ring | Crate | Holds | May depend on |
|---|---|---|---|
| Entities | `burrow-domain` | Desk, shelf, computer, layout rev, control, screen edges, notice rules. Time and ids are arguments. | serde, thiserror |
| Use cases | `burrow-app` | `State`, `Msg`, `Effect`, `update(&mut State, Msg) -> Vec<Effect>`, the port traits, the core loop | domain, serde, thiserror |
| Adapters | `burrow-discovery`, `burrow-net`, `burrow-input`, `burrow-clipboard`, `burrow-store` | One mechanism each, behind its port | app, domain, that mechanism |
| Adapters | `burrow-ui` | GPUI views, the tray, OS notifications | app, domain, gpui, tray-icon |
| Tests | `burrow-testkit` | A fake for every port, builders, the contract suites, the architecture test | app, domain |
| Main | `burrow` (bin) | Picks the adapters, wires them, runs. No logic. | all |

- Dependencies point inward only. Adapters never use each other.
- Domain and app have no I/O, clock, randomness, async runtime, GPUI or OS crate. The architecture test reads every `crates/*/Cargo.toml` and fails on a dependency the table does not allow.
- The core loop (`burrow_app::run`) is one plain thread: it takes `Msg` from one channel, calls `update`, and hands each `Effect` to a port. Ports return at once; an adapter that needs async work does it inside. The bin makes one tokio runtime and gives its `Handle` to the adapters that need it. No tokio type appears in a port.
- The UI loop is GPUI's. It gets a `Snapshot` after each `update` that changed the state, renders the latest one, and sends `Msg`. The pointer never waits for rendering.

## Hexagonal: ports and adapters

- Driving side: everything that happens to the app (a click, a key, a packet, a computer found nearby, a timer) arrives as a `Msg`.
- Driven side: everything the app wants done is an `Effect`. The core loop turns it into a port call, and the result comes back as a `Msg`.
- Ports live in `burrow_app::port`, one module each: `Discovery`, `Transport`, `InputCapture`, `InputEmulation`, `Clipboard`, `Store`, `Notifier`, `Clock`. Name ports and methods after what the app needs (`Transport::send_pointer`), never after the mechanism.
- Each port has its own error enum. Adapters map their mechanism's errors into it; no mechanism type (quinn, mdns-sd, arboard, OS handles) crosses a port.
- Adapters only translate. A decision found in an adapter or in the UI moves into `burrow-app`.
- `burrow-testkit` has, per port, one fake and one contract suite. The suite runs against the fake and the real adapter; the real run is `#[ignore]` when it needs an OS or a network, and runs in CI. `Transport`'s fake is in memory, so two or three computers run together in one test.
- The domain is symmetric (`PLAN.md` §0): no server and no client, in names or in code.

## Feature-Sliced Design 2.1: inside `burrow-ui`

FSD v2.1 (https://feature-sliced.design) organises the UI only; the core follows the rings above. Its layers are the top-level modules of `burrow-ui`, from top to bottom:

| Layer | Holds in Burrow |
|---|---|
| `app` | Window setup and chrome, theme switching, actions and keymap, the tray, OS notifications, the root view |
| `pages` | One slice per screen, such as `desk`, `settings`, `debug` |
| `widgets` | Large blocks used by two or more slices above |
| `features` | User actions used by two or more slices above, such as removing a computer |
| `entities` | How one business thing looks where several slices show it, such as `computer` (card and ring) |
| `shared` | Nothing with business words: theme tokens, fonts, plate and cut drawing, icons, buttons, fields, switches |

- No `processes` layer: FSD deprecated it.
- Import rule: a slice imports only from layers strictly below its own. Slices on the same layer never import each other. `app` and `shared` have no slices, and their segments may use each other.
- Public API: a slice is a module file such as `pages/desk.rs`. It declares its segments as private modules and re-exports what others may use (`pub(crate) use ui::DeskPage;`), so Rust privacy blocks reaching inside it.
- Segments are named by purpose: `ui` (views and elements), `model` (view state only: hover, drag, the open panel), `api` (the `Msg` it sends and the snapshot fields it reads), `lib`, `config`. Never `components`, `types`, `utils` or `helpers`.
- Pages first, the change in 2.1: write new code in the page that uses it, and stop there. Move it down to `widgets`, `features` or `entities` only when a second user appears. No empty layers or slices.
- Cross-references between entities use FSD's `@x`: `entities/a/@x/b` becomes the module `entities::a::x::b`, the only part of `a` that `b` may import. Only on `entities`.
- A `model` segment holds view state. Rules about the desk, control and notices come from `burrow-app` in the snapshot.
- FSD's `entities` layer is not GPUI's `Entity<T>`.
- The architecture test checks the import rule, that nothing outside a slice names its segments, and that each slice below `pages` has at least two users.
- Porting `design/gpui`: theme, draw and assets go to `shared`; chrome and tray go to `app`; everything else starts in the page that uses it. The Library (the parts catalogue) stays in the prototype.

## Clean Code

- Use the design's glossary: desk, shelf, computer, this computer, in control, notice, toast, layout rev. The same words in types, functions, tests and UI.
- Small modules and functions, one level of abstraction each. Comments say why, not what.
- Make wrong states unrepresentable: newtypes for ids, fingerprints, ports and revs; enums instead of flag booleans or pairs of `Option`s.
- Smallest visibility that works: private, then `pub(crate)`, then `pub`.
- Errors: `thiserror` in libraries, `anyhow` only in the binary and tests. No `unwrap`/`expect` outside tests unless a comment states the invariant.
- `unsafe` only in adapters that call OS APIs, each block with a `// SAFETY:` comment.
- Abstractions are earned: a trait exists because it has two implementations (the real one and the fake, or one per OS). No code for a later slice.
- Lints in the root `Cargo.toml`: deny `dbg_macro`, `todo`, `print_stdout`, `redundant_clone`; `clippy::pedantic` warns, with a short allow-list.
- A change is done when `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace` and `reuse lint` pass. CI runs the same on macOS, Windows and Linux.

## Tests: spend them where they are cheap

- Most tests are plain `#[test]` and proptest on `burrow-domain` and `burrow-app`, with fakes from `burrow-testkit`. They run in milliseconds with no GPUI, I/O or sleeping.
- The contract suites and the in-memory `Transport` are described under Hexagonal.
- The wire protocol and the settings file get insta snapshots.
- UI tests use `#[gpui::test]`, `TestAppContext` and `VisualTestContext`: a click sends the right `Msg`, state shows as the right text and accessible name, and `debug_bounds` shows that nothing moves (port the Svelte tests in `design/src/routes/page.svelte.spec.ts`). Pixel checks are a few `HeadlessAppContext` screenshots of key screens, updated on purpose.
- End-to-end runs on two real computers happen only before a preview tag.
- Don't mock our own code with mockall when a fake is simpler; don't test GPUI itself; don't sleep: use the fake `Clock` and GPUI's deterministic scheduler.
- Tools: cargo-nextest, proptest, insta, cargo-llvm-cov, cargo-mutants (on the domain, now and then), criterion for the input hot path.

## Rust ecosystem: use it, and check GitHub first

- Before writing something, look for a maintained crate. Judge it on GitHub (last commit, open issues, licence, who depends on it), not only on crates.io. Record each pick with version, date and reason in `design/ARCHITECTURE.md` §5.
- Current picks: GPUI, tray-icon (+ ksni on Linux), GPUI `show_system_notification`; tokio + quinn with `rustls-aws-lc-rs` (post-quantum X25519MLKEM768 by default) and rcgen; mdns-sd; arboard; lan-mouse's `input-capture` and `input-emulation`, with objc2-core-graphics, windows, ashpd + reis, x11rb and evdev for what they lack; serde + toml_edit + etcetera; postcard on the wire; tracing.
- Avoid: bincode (unmaintained, RUSTSEC-2025-0141), rdev and rdevin (unmaintained), directories (archived), the ring TLS provider (no post-quantum key exchange), enigo beyond prototypes.
- Release profile like Zed's: `lto = "thin"`, `codegen-units = 1`, `debug = "limited"`. Measure before optimising; keep the input hot path free of allocations.
- Reference projects: lan-mouse (GPL-3.0-or-later; reuse with its notices), oink (GPL-3.0-only; see Licences), rkvm, mykvm, zerog and esparrier (MIT; reuse with their notices).

## GPUI

- GitHub main is far ahead of crates.io (`gpui` 0.2.2 from October 2025; `gpui_platform` is not published). Depend on `zed-industries/zed` by full commit SHA in `[workspace.dependencies]` and commit `Cargo.lock`. Start from the pin in `design/gpui/Cargo.toml`.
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

# Next: where to start, and what not to do

Start with slice 1, discovery, in this order:

1. The workspace: the root `Cargo.toml` with `[workspace.dependencies]`, the lints and the release profile; `rust-toolchain.toml` on the channel Zed's own `rust-toolchain.toml` names at the pinned commit; `deny.toml`; a CI workflow running the done-checks on macOS, Windows and Linux. Create only the crates slice 1 needs: `burrow-domain`, `burrow-app`, `burrow-testkit`, `burrow-discovery`, `burrow-ui`, `burrow`. The others come with their slice.
2. The architecture test, before any feature code.
3. Domain and app, tests first with the fake `Discovery` and `Clock`: a computer found nearby goes on the shelf, and the found-nearby notice follows the notice rules in `PLAN.md` §5.
4. `burrow-discovery` on mdns-sd, passing the `Discovery` contract suite.
5. `burrow-ui`: `app` and `pages/desk`, showing the shelf from the snapshot, ported from `design/gpui` and checked against the Svelte draft.
6. Slice 1 is done when two real computers running `burrow` see each other on the shelf and the notice appears.

Don't:

- Touch `main`, the upstream Deskflow repository, or any 1.x code.
- Redo the research. The picks in `ARCHITECTURE.md` §5 stand until one fails in practice; then record why and what replaces it.
- Build ahead: no crate, port, layer or slice before the slice that needs it, and no UI-only phase on fakes.
- Redesign. The look and behaviour are fixed by the Svelte draft; port them. Don't reorganise the Svelte draft or grow `design/gpui`, unless the user asks or a GPUI feature must be proven before `burrow-ui` uses it.
- Commit red, or hide an exit code behind a pipe such as `| tail`. Run the done-checks and read their result.
