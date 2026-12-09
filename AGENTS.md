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
| Feature-Sliced Design 2.1 | The module tree and the roles inside `burrow-ui` | Rust privacy, and the architecture test |
| Clean Code | Everything inside a module: names, functions, types, errors | rustfmt, clippy (pedantic), the role review |

Read first: `HANDOFF.md` (where the work stands and what comes next), `design/PLAN.md` (what the app must do) and `design/ARCHITECTURE.md` (why each rule here exists, and the research). The Svelte draft in `design/` specifies the look and behaviour; its browser tests are the spec for "nothing moves". `design/gpui/` proved that GPUI can draw it.

This file holds the rules for every session; the state of the work goes in `HANDOFF.md`. Every rule has its reason in `ARCHITECTURE.md`, and a rule whose reason is gone is a candidate for removal.

## Clean Architecture: rings

One binary and one process, a modular monolith: the window, the tray and the core run together, and `--headless` runs the same binary without a window. The boundaries are crates and traits, not processes. The only other process planned is a small Windows service for the sign-in and UAC screens, later.

A Cargo workspace at the repo root, with the crates in `crates/`. `design/gpui` stays outside it.

| Ring | Crate | Holds | Workspace crates it may use | Outside crates it may use |
|---|---|---|---|---|
| Entities | `burrow-domain` | Desk, shelf, computer, layout rev, control, screen edges, notice rules. Time and ids are arguments. | none | serde, thiserror |
| Use cases | `burrow-app` | `State`, `Msg`, `Effect`, `update(&mut State, Msg) -> Vec<Effect>`, `Snapshot`, the ports, the core loop | domain | serde, thiserror, tracing |
| Adapters | `burrow-discovery`, `burrow-net`, `burrow-input`, `burrow-clipboard`, `burrow-store` | One mechanism each, behind its port | app, domain | its mechanism (`ARCHITECTURE.md` §5), thiserror, tracing |
| Adapters | `burrow-ui` | GPUI views, the tray, OS notifications | app, domain | gpui, gpui_platform, tray-icon, thiserror, tracing |
| Tests | `burrow-testkit` | A fake for every port, builders, the contract suites, the architecture test | app, domain | test tools |
| Main | `burrow` (bin) | Picks the adapters, wires them, runs. No logic. | all | anyhow, tokio, tracing-subscriber |

- Dependencies point inward only. Adapters never use each other.
- The last column is an allow-list for normal dependencies (dev-dependencies are free). The architecture test holds every `crates/*/Cargo.toml` to it. Widening it is a decision about structure: ask the user first.
- Domain has no I/O, clock, randomness, async runtime, logging, GPUI or OS crate. App adds only the `tracing` facade; the subscriber is set up in the bin.
- The core loop (`burrow_app::run`) is one plain thread: it takes `Msg` from one channel, calls `update`, and hands each `Effect` to a port. Ports return at once; an adapter that needs async work does it inside. The bin makes one tokio runtime and gives its `Handle` to the adapters that need it. No tokio type appears in a port.
- The UI loop is GPUI's. It gets a `Snapshot` after each `update` that changed the state, renders the latest one, and sends `Msg`. The pointer never waits for rendering.

## Hexagonal: ports and adapters

- Driving side: everything that happens to the app (a click, a key, a packet, a computer found nearby, a timer) arrives as a `Msg`.
- Driven side: everything the app wants done is an `Effect`. The core loop turns it into a port call, and the result comes back as a `Msg`.
- No skipping: every path is UI → `Msg` → `update` → `Effect` → port. The UI never calls a port or an adapter.
- Ports live in `burrow_app::port`, one module each: `Discovery`, `Transport`, `InputCapture`, `InputEmulation`, `Clipboard`, `Store`, `Notifier`, `Clock`. Name ports and methods after what the app needs (`Transport::send_pointer`), never after the mechanism.
- A port module holds the trait and the types it speaks, nothing else: no logic, no implementation.
- Each port has its own error enum. Adapters map their mechanism's errors into it; no mechanism type (quinn, mdns-sd, arboard, OS handles) crosses a port.
- Adapters only translate. A decision found in an adapter or in the UI moves into `burrow-app`.
- The network is a trust boundary. `burrow-net` decodes every frame with a size limit and drops what fails; `burrow-app` acts on input, layout and clipboard only from computers whose fingerprint is trusted.
- `burrow-testkit` has, per port, one fake and one contract suite. The suite runs against the fake and the real adapter; the real run is `#[ignore]` when it needs an OS or a network, and runs in CI. `Transport`'s fake is in memory, so two or three computers run together in one test.
- A fake works with no real I/O. The bin and the tests assemble the same `burrow_app::run`, one with real adapters and one with fakes; nothing falls back to a real adapter when a fake is missing.
- The domain is symmetric (`PLAN.md` §0): no server and no client, in names or in code.

## Feature-Sliced Design 2.1: inside `burrow-ui`

FSD v2.1 (https://feature-sliced.design) organises the UI only; the core follows the rings above. Its layers are the top-level modules of `burrow-ui`, from top to bottom:

| Layer | Holds in Burrow |
|---|---|
| `app` | Window setup and chrome, theme switching, actions and keymap, the tray, OS notifications, the root view |
| `pages` | One slice per screen, such as `desk`, `settings`, `debug` |
| `widgets` | Large self-contained blocks used by two or more slices above |
| `features` | Things the user does, used by two or more slices above, such as removing a computer |
| `entities` | How one business thing looks where several slices show it, such as `computer` (card and ring) |
| `shared` | Nothing with business words: theme tokens, fonts, plate and cut drawing, icons, buttons, fields, switches |

- No `processes` layer: FSD deprecated it. `pages` is open: GPUI has no router to stand in for it.
- Import rule: a slice imports only from layers strictly below its own. Slices on the same layer never import each other. `app` and `shared` have no slices, and their segments may use each other.
- Address: a file states its role by where it is and what it is called, layer / slice / segment / file, such as `pages/desk/ui/shelf_view.rs`. One role type per file, and the file is named after that type.
- Public API: a slice is a module file such as `pages/desk.rs`. It declares its segments as private modules and re-exports what others may use (`pub(crate) use ui::DeskScreen;`), so Rust privacy blocks reaching inside it. Re-export only what another slice uses today. No re-exports at a layer's root and no glob re-exports. `shared` has no public API file: use its parts by full path (`crate::shared::ui::button::Button`).
- Segments are named by purpose: `ui` (Views and Screens, with the State and Actions they take), `model` (view state that outlives one view), `api` (the bridge to the core: the presentation transform and the `Msg` the slice sends), `lib` (pure helpers), `config` (constants). Never `components`, `types`, `utils` or `helpers`.
- Cross-references between entities use FSD's `@x`: `entities/a/@x/b` becomes the module `entities::a::x::b`, the only part of `a` that `b` may import. Only on `entities`, and kept small: merging the two entities comes first.
- FSD's `entities` layer is not GPUI's `Entity<T>`.

### Roles

| Role | Named | What it is | Never |
|---|---|---|---|
| View | `…View` | A GPUI `RenderOnce` that draws from its State and reports input through its Actions. It renders with stub props alone. Look-only state (hover, open, focus) may live in GPUI keyed state (`window.use_keyed_state`). | Uses `burrow_app`, the snapshot, `Msg`, the slice's `api` or a Screen (`CORE_IN_VIEW`) |
| Screen | `…Screen` | A GPUI `Render` entity that binds one View to the core: it builds the View's State from the snapshot through the slice's `api`, turns its Actions into `Msg`, and owns view-only state and task lifetimes. Only in `app`, `pages` and `widgets`. | Holds a business rule, or draws anything but its View |
| State | `…State` | The plain values a View needs, already prepared for display | Carries handles, channels or snapshot types |
| Actions | `…Actions` | The callbacks a View takes, one per thing the user can do there | Does the work itself |
| Presentation transform | `fn …_state(&Snapshot) -> …State`, in `api` | A pure function from the snapshot to a State | Touches GPUI or I/O |

- Wanting a Screen in `entities` means the thing is a widget: entities have Views only.
- When a Screen grows logic, the rule moves to `burrow-app` and the view state to the slice's `model`.

### Where code is born, and when it moves

1. It is born in the page that uses it. Many things never leave.
2. It moves down only when a second slice uses it: how one business thing looks goes to `entities`, something the user does to `features`, a self-contained block to `widgets`, and a part with no business words to `shared` if it passes the four tests below.
3. When unsure, it goes to the higher layer (`widgets`).
4. When its users drop to one, it moves back up (`INSIGNIFICANT_SLICE`).

- A move, its public API and the rewritten imports go in one commit.
- `shared`'s four tests, all of which must pass: no business words in its name, fields, default text or the types it uses; it would work in another product with only the theme tokens changed; its shape is owned by the design (the parts in the Svelte draft), not by one screen; it has two call sites, or the design names it as a standard part.
- A `shared` View has no default text. Its words are required fields, given by the caller.
- Before making a View, look for one: the Library first, then `rg`. If it exists, use it; if it falls short, add a variant; make a new one only when neither works. The second hand-made copy of a pattern is the moment to promote it.

### Where state lives

Ask from the top; the first yes decides.

| Question | Where | Owner |
|---|---|---|
| Must other computers see it? (desk, layout rev, control) | `burrow-app` `State` | app |
| Must it survive a restart? (settings, trusted fingerprints) | `Store`, through `burrow-app` | app |
| Is it a business decision? | `burrow-app` `State` | app |
| Must it outlive one view in this window? (current page, theme) | the `app` layer of `burrow-ui` | `app` layer |
| Is it only how one view looks right now? (hover, drag ghost, open menu) | the Screen's fields, or the View's keyed state | Screen or View |

### Look

- Colours, sizes and fonts come from the theme tokens in `shared`. A colour literal (`rgb(`, `rgba(`, `hsla(`) anywhere else is a violation (`RAW_COLOR_LITERAL`).
- Light and dark are switched in one place, the `app` layer.
- The Library, a page that debug builds open with `--library`, is this app's stories: every `shared` View appears there in all its states, and every slice View in the states it can be in (such as an empty, a full and an offline shelf).
- Porting `design/gpui`: theme, draw and assets go to `shared`; chrome and tray go to `app`; the Library becomes a debug page; everything else starts in the page that uses it.

## Clean Code

- Use the design's glossary: desk, shelf, computer, this computer, in control, notice, toast, layout rev. The same words in types, functions, tests and UI.
- One thing, one name: before naming, search for the name already used for the same thing (no `Modal` beside `Dialog`).
- Small modules and functions, one level of abstraction each. Comments say why, not what.
- Make wrong states unrepresentable: newtypes for ids, fingerprints, ports and revs; enums instead of flag booleans or pairs of `Option`s.
- Smallest visibility that works: private, then `pub(crate)`, then `pub`. `unreachable_pub` warns.
- Every View in `shared` and each of its fields has a doc comment (`#[warn(clippy::missing_docs_in_private_items)]` on `mod shared`).
- Errors: `thiserror` in libraries, `anyhow` only in the binary and tests. No `unwrap`/`expect` outside tests unless a comment states the invariant.
- `unsafe` only in adapters that call OS APIs, each block with a `// SAFETY:` comment.
- Silence a lint only with `#[expect(lint, reason = "…")]`, never `#[allow]`. Clippy's `allow_attributes` and `allow_attributes_without_reason` enforce it, and an `#[expect]` that stops firing warns, so no dead silencer stays.
- Abstractions are earned: a trait exists because it has two implementations (the real one and the fake, or one per OS). No code for a later slice.
- Lints in the root `Cargo.toml`: deny `dbg_macro`, `todo`, `print_stdout`, `redundant_clone`; warn `clippy::pedantic` (with a short allow-list), `unreachable_pub`, `clippy::allow_attributes`, `clippy::allow_attributes_without_reason`.

## Checks, exceptions and review

- A change is done when `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace` and `reuse lint` pass. CI runs the same on macOS, Windows and Linux.
- The architecture test is in `burrow-testkit`. It reads the manifests and parses the sources with `syn`, and reports one line per violation: `✗ RULE path:line — message`. Its rules: `CRATE_DEPENDENCY_FORBIDDEN`, `EXTERNAL_CRATE_UNLISTED`, `LAYER_IMPORT_UPWARD`, `CROSS_SLICE_IMPORT`, `DEEP_IMPORT_INTO_SLICE`, `INSIGNIFICANT_SLICE`, `CORE_IN_VIEW`, `RAW_COLOR_LITERAL`, and the exception rules below.
- The only way to turn an architecture rule off is one entry in `architecture.toml` at the repo root: `{ rule, path, reason, until }`, where `path` covers the files under it and `until` is a date. An entry that is malformed, names an unknown rule, has expired or no longer covers a violation fails the test (`EXCEPTION_INVALID`, `EXCEPTION_RULE_UNKNOWN`, `EXCEPTION_EXPIRED`, `EXCEPTION_UNUSED`).
- Passing checks don't prove the roles are right. Before committing, review each changed file against its role: is every decision in `burrow-app`, every piece of I/O in an adapter, every bit of state where the table puts it? Give each finding as path:line, role, rule, evidence, the right owner, and certainty (certain, inferred or unverified). A missing result is not a pass.

## Tests: spend them where they are cheap

| What | Test | Tool |
|---|---|---|
| Domain rules and `update` | Required: plain tests and properties, in milliseconds, with no GPUI, I/O or sleeping | `#[test]`, proptest, testkit fakes |
| Several computers | Symmetric peers, control, a computer leaving | the in-memory `Transport` |
| Each port | One contract suite, run on the fake and on the real adapter | testkit |
| Each adapter | Required: its own parsing, mapping and error translation, tested beside it | `#[test]` |
| Wire protocol, settings file | Snapshots | insta |
| Presentation transforms | Required: snapshot in, State out | `#[test]` |
| `shared` Views | Required: every state in the Library, rendered by one test | `#[gpui::test]` |
| Slice Views | Their states in the Library | Library |
| Screens | No logic, so only: a click sends the right `Msg`, and nothing moves (`debug_bounds`; port the Svelte tests in `design/src/routes/page.svelte.spec.ts`) | `VisualTestContext` |
| Key screens | A few pixel screenshots, updated on purpose | `HeadlessAppContext` |
| End to end | Two real computers, only before a preview tag | by hand |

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

# Don't

- Touch `main`, the upstream Deskflow repository, or any 1.x code.
- Redo the research. The picks in `ARCHITECTURE.md` §5 stand until one fails in practice; then record why and what replaces it.
- Build ahead: no crate, port, layer or slice before the slice that needs it, and no UI-only phase on fakes.
- Redesign. The look and behaviour are fixed by the Svelte draft; port them. Don't reorganise the Svelte draft or grow `design/gpui`, unless the user asks or a GPUI feature must be proven before `burrow-ui` uses it.
- Commit red, or hide an exit code behind a pipe such as `| tail`. Run the done-checks and read their result.
- Put private material in this public repository: chat quotes, content from private repositories, credentials. Write decisions in your own words.
