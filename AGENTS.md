# Branches

- Burrow 2.0 is a new Rust app developed on `main`. Target `main` with pull requests.
- Tag stable releases `v2.x.y` and publish the macOS and Windows packages together as Latest.
- Tag previews `v2.0.0-next.N` and publish them as GitHub pre-releases. Never mark a preview as Latest.
- Debug and release builds are the same app. Both use `io.github.bunny-holes.burrow`, the name `Burrow` and the data folder `burrow`. They share the identity key, desk and permissions. Use `BURROW_LOG` for more detail. The debug-only `--library` opens without the core and leaves the identity alone.

# Burrow 2.0: four ideas

| Idea | Governs | Checked by |
|---|---|---|
| Clean Architecture | Which crate may depend on which: rings that point inward | Cargo, the architecture test |
| Hexagonal (ports and adapters) | How the core meets the world: ports in `burrow-app`, one adapter crate per mechanism | The port traits, the contract suites |
| Feature-Sliced Design 2.1 | The module tree and roles inside `burrow-ui` (`design/UI.md`) | Rust privacy, the architecture test |
| Clean Code | Everything inside a module: names, functions, types, errors | rustfmt, clippy, your review |

When a choice is unclear, the idea that governs that part decides it.

Read first: `HANDOFF.md` (where the work stands, what comes next, what failed), `design/PLAN.md` (what the app must do), `design/CONCEPT.md`, the site’s [/concept/](https://burrow.xiyo.dev/concept/) and `design/UI.md` before touching `burrow-ui`. The reasons for these rules and the research behind the picks are in `design/ARCHITECTURE.md`. The Svelte draft in `design/` specifies the look and behaviour; `design/gpui/` proved GPUI can draw it.

## Clean Architecture: rings

One binary. On macOS and Linux one process: the window, the tray and the core run together. On Windows the core runs apart from its window, so it drives the computer's own screen, the lock screen, the sign-in screen and elevation prompts included: the service `Burrow` (LocalSystem) only supervises and starts the core as SYSTEM in the session on the screen (`burrow service core`), and `burrow` opens the window alone in the signed-in user's session. They talk over a local pipe (`burrow-pipe`) that carries only what `Presenter` and `Notifier` are told one way and the window's `Msg`s the other, never a port's events. Boundaries are otherwise crates and traits, not processes. Later, not now: `--headless` (the same binary without a window).

A Cargo workspace at the repo root, crates in `crates/`; `design/gpui` is excluded from it.

| Ring | Crate | Holds | Uses |
|---|---|---|---|
| Entities | `burrow-domain` | Places, desk, shelf, computer, layout rev, control, screen edges, notice rules. Time and ids are arguments. | — |
| Use cases | `burrow-app` | `State`, `Msg`, `Effect`, `Snapshot`, `update`, the ports, the core loop | domain |
| Adapters | `burrow-network`, `burrow-discovery`, `burrow-net`, `burrow-input`, `burrow-clipboard`, `burrow-airdrop`, `burrow-remote-desktop`, `burrow-rdp`, `burrow-store`, `burrow-commands`, `burrow-updates` | One mechanism each, behind its port | app, domain |
| Adapters | `burrow-ui` | GPUI views, the tray, the `Presenter` and `Notifier` adapters | app, domain |
| Adapters | `burrow-pipe` | The `Presenter` and `Notifier` of a core whose window is in another process, and the window's end of that pipe | app, domain |
| Adapters | `burrow-service` | The Windows service: which session runs the core, when it starts again, installing it | — |
| Tests | `burrow-testkit` | Fakes, builders, contract suites, the architecture test | app, domain |
| Main | `burrow` (bin) | Picks the adapters, wires them, runs; the system `Clock`. No decisions. | all |
| Tools | `xtask` (bin) | The developer commands, `cargo xtask <word>`. Not part of the app. | — |

- Dependencies point inward only. Adapters never use each other.
- Outside crates: domain uses only serde and thiserror; app adds the `tracing` facade. Widening either is a decision about structure: ask the user. Their `clippy.toml` disallows clocks, files, network, environment and sleeping. Other crates take what their mechanism needs and record it in `ARCHITECTURE.md` §5.

## The core loop

- `burrow_app::run` is one plain thread. For each `Msg` it reads `Clock` once and calls `update(&mut State, now: Timestamp, Msg, &mut Vec<Effect>) -> Changed`, then hands each `Effect` to a port. The effect buffer is reused, so a pointer event allocates nothing. `Timestamp` is a domain newtype over a monotonic duration.
- Ports return at once; async work stays inside the adapter. The bin makes one tokio runtime and gives its `Handle` to the adapters that need it. No tokio type appears in a port.
- Only when `update` returns `Changed` does `run` hand a `Snapshot` to `Presenter`. `burrow-ui` implements `Presenter` and `Notifier` by pushing into one awaitable channel that one GPUI foreground task drains, keeping the latest `Snapshot`. No polling timers.
- A fact only the UI knows but the core decides on (is the window active) arrives as a `Msg` and is kept in `State`. The UI never routes a notice itself.
- A window with the screen of another computer has a loop of its own, `burrow_app::remote_screen::run`, of the same shape. It runs in the process of the window on every system. The password and the screen never go to the desk's core, which runs as SYSTEM on Windows, nor over its pipe.
- A panic on any thread ends the process: the panic hook logs it, and release builds use `panic = "abort"`. Quitting is a `Msg`: the loop stops every port, the bin joins it, then GPUI exits.

## Hexagonal: ports and adapters

- Everything that happens to the app (a click, a key, a packet, a computer found nearby, a timer) arrives as a `Msg`. Everything it wants done is an `Effect`, which the loop turns into a port call.
- No skipping: UI → `Msg` → `update` → `Effect` → port. The UI never calls a port or an adapter.
- Ports live in `burrow_app::port`, one module each: `Network`, `Discovery`, `Transport`, `InputCapture`, `InputEmulation`, `Clipboard`, `AirDrop`, `RemoteDesktop`, `ShownCertificate`, `RemoteScreen`, `Store`, `Updates`, `Commands`, `Remote`, `Presenter`, `Notifier`, `Clock`. Name them after what the app needs (`Transport::send_pointer`), never after the mechanism. A port module holds the trait and the types it speaks, nothing else.
- A port that produces events is started with a sink for its own event type (`port::discovery::Event`). Adapters and contract suites never name `Msg`; `run` maps port events into `Msg`.
- A port whose adapter can fail has its own error enum; no mechanism type (quinn, mdns-sd, arboard, OS handles) crosses a port. Errors tell "a permission is needed" apart from "it failed".
- Adapters only translate. A decision found in an adapter or in the UI moves into `burrow-app`.
- What comes from the network is a claim. `burrow-discovery` cleans every mDNS record and `burrow-net` checks every frame's length before decoding (`PLAN.md` §1, §3). `burrow-app` acts on input, layout and clipboard only from trusted fingerprints.
- `burrow-testkit` has a fake for every port, and a contract suite for every port whose real adapter CI can drive, run on both (`#[ignore]` when it needs an OS or a network; `--run-ignored only` runs those). `Presenter`, `Notifier` and `Clock` are checked by hand before a preview. `Transport`'s fake is in memory, so several computers run in one test.
- The bin and the tests assemble the same `burrow_app::run`, one with real adapters and one with fakes.
- The domain is symmetric (`PLAN.md` §0): no server and no client, in names or in code.

## UI: Feature-Sliced Design 2.1 inside `burrow-ui`

The rules are in `design/UI.md`. The short version:

- Layers are top-level modules: `app`, `pages`, then `widgets`, `features`, `entities` (only when code is sent there), then `shared`. Import only from layers below; slices on one layer never import each other.
- Code is born in the page that uses it and moves down only when a second slice uses it.
- A `…View` draws from plain values and callbacks and never sees `burrow_app`. A `…Screen` binds one View to the snapshot through a pure `fn …_state(&Snapshot)` and sends `Msg`.
- Burrow draws nothing saseon does not have. saseon is made for its owner's apps, as a backend-for-frontend is, and does all of their UI: every control, the window with its frame, title strip and keys (`saseon::open_window`, `WindowBorder`, `TitleBar`), the colours, the drawing and the text come from it. When Burrow needs a part, a look or a window behaviour saseon lacks, it is made in saseon first, generic and with its tests, and Burrow then uses it. Burrow keeps only what is Burrow's: its logo, its words, its data, and how saseon's parts are laid out on its screens. The logo is the one thing it draws itself: the architecture test fails on any other look given by a value, drawing or control made here (`design/UI.md`).
- Colours come only from the theme tokens of saseon (`saseon::theme`): the line language, taken out of `shared` into its own repository (bunny-holes/saseon, MIT OR Apache-2.0, 2026-12-11) so other apps can use it. Burrow's own colours (the logo's) are in `shared/theme.rs`. The draft takes the same line language from saseon's web package (`saseon/theme.css`, `saseon/line.css`). A part of saseon is changed there and merged into its `main`. Burrow follows that `main` (and jeopseon's) in `Cargo.toml` and `design/package.json`; the locks keep the commit, and `cargo update -p saseon -p jeopseon` and `pnpm --dir design update saseon` take the latest.
- The draft says what stands on each screen, where, in which words and states, and what it does. How a part looks is saseon's, also where the draft draws it otherwise (2026-12-25, #64). The screens are ported whole now, before the features behind them: where the core has no data yet, a View shows the draft's empty or stopped state, never invented data, and a control whose action has not come yet is drawn and does nothing. A change of look is checked by the text snapshots the tests keep; pictures beside the draft come only at the last comparison (`design/UI.md`, "Porting the draft").

## Clean Code

- Use the design's glossary: desk, shelf, computer, this computer, in control, notice, toast, layout rev. The same words in types, functions, tests and UI. One thing, one name: look for the name already used before making one up.
- Small modules and functions, one level of abstraction each. Comments say why, not what.
- Make wrong states unrepresentable: newtypes for ids, fingerprints, ports and revs; enums instead of flag booleans or pairs of `Option`s.
- Smallest visibility that works: private, then `pub(crate)`, then `pub`.
- Errors: `thiserror` in libraries, `anyhow` in the binary and tests. No `unwrap` outside tests; `expect("…")` says why it cannot fail.
- `unsafe` only in adapters that call OS APIs, each block with a `// SAFETY:` comment. Every other crate has `#![forbid(unsafe_code)]`.
- Silence a lint only with `#[expect(lint, reason = "…")]`, never `#[allow]`. When it fires on some targets or OSes only, scope it with `cfg_attr`.
- A trait exists because it has two implementations (the real one and the fake, or one per OS). No code for a later slice.
- Logs never hold typed text, clipboard contents or key material. Key codes and pointer positions appear only at `trace`.
- Lints are set in the root `Cargo.toml`, and every crate has `[lints] workspace = true`. Deny `dbg_macro`, `todo`, `print_stdout`. Warn `clippy::pedantic` (`priority = -1`) except `cast_precision_loss`, `cast_possible_truncation`, `cast_sign_loss`, `unreadable_literal`, `too_many_lines`, `module_name_repetitions`, `must_use_candidate`, `missing_errors_doc`. Also warn `unreachable_pub`, `clippy::allow_attributes`, `clippy::allow_attributes_without_reason`, `clippy::unwrap_used`, `clippy::undocumented_unsafe_blocks`, `clippy::redundant_clone`.

## Homepage and documentation

- `site/` uses SvelteKit, Tailwind v4 and Skeleton v5 on vite-plus, with the same versions as the draft. Use saseon's default scheme and tokens. Never write a colour in a page. The build reads the workspace version, draft cover and notes, plan and UI guide from this repository. Fail on a missing source or name.
- Use Paraglide JS messages for English (default) and Korean (`/ko/`) site text. Keep translations beside their sources in `design/CONCEPT.ko.md` and `docs/ko/`, and update both in the same PR. The changelog stays in English.
- Link downloads only to actual assets returned by GitHub Releases for bunny-holes/burrow. Fail on an unknown asset.
- `cargo xtask site --deploy` builds and checks the site, then publishes `target/site` at https://burrow.xiyo.dev with Wrangler.
- Write the README and `docs/*.md` in English. Link each guide from `docs/README.md`. Describe what the current build does and label unfinished controls. Keep the design notes where they are. The homepage, concept, downloads, guides and changelog are prerendered and send no script. The interactive draft lives separately at `/draft/`.

## Developer commands

- Every developer task is `cargo xtask <word>`, and `cargo xtask` says what each takes. `check` (Clippy), `test`, `verify` and `clean` are the same in all our repositories and come from `jeopseon-tasks` (bunny-holes/jeopseon). `dev`, `desktop`, `mac`, `dist`, `site` and `compare` are Burrow's, in Rust in `crates/xtask`. No other aliases and no shell scripts; a helper that has to be in another language is run by a command (`scripts/ui-compare.mjs` by `cargo xtask compare`).
- `target` stays, warm, for the next command. After each, what no command uses any more is removed, so it does not grow: do not delete it when the work is done. Build through `cargo xtask` and not with a cargo command of your own, whose other choice of crates asks the dependencies for other features and builds them again. `check -p <crate>` and `test -p <crate>` narrow what is built without that.
- What a command makes of a build comes about in a folder of its own under `target/jobs`, which is removed at the end, also when it fails or is stopped. A new result replaces the one before only once it is whole.
- Installing (`--install`, and `cargo xtask dev` on a Mac), publishing (`--deploy`) and uploading happen only when asked for.

## Checks

- For site, documentation or draft changes run `cargo xtask site`. It installs from frozen lockfiles, runs svelte-check and vp check for the site, builds it, checks every document page, script tags and colour literals, then assembles `target/site` with the draft. For draft changes also run `pnpm --dir design check` and `pnpm --dir design test`.

- A change is done when `cargo xtask verify` passes: rustfmt, cargo-deny, Clippy with warnings as errors, the tests. Run it on this Mac before each commit, and `cargo xtask verify --all`, which adds the ignored tests, when a change touches an adapter or the core loop. `.github/workflows/ci.yml` runs `cargo xtask verify --all` on Linux and Windows, plus `reuse lint`. It is the only check that compiles the Windows code of `burrow` and `burrow-net`: a Mac cannot build aws-lc-sys for Windows.
- The architecture test in `burrow-testkit` grows with the code. It reports `✗ RULE path:line — message`, every rule has one fixture that breaks it, and a rule that read no file fails. With the workspace: `CRATE_DEPENDENCY_FORBIDDEN`, `EXTERNAL_CRATE_UNLISTED` (domain and app), `GPUI_OUTSIDE_SASEON` (every crate), `LINTS_NOT_INHERITED`, read from `cargo metadata`. With `burrow-ui`: the rules in `design/UI.md`.
- A violation is fixed, not silenced. If one has to stay, ask the user; a dated exception file comes then.
- Passing checks don't prove the roles are right. Before committing, read the diff once more: every decision in `burrow-app`, every piece of I/O in an adapter, every bit of state where `design/UI.md` puts it.
- A change starts from an issue and reaches `main` through a pull request. A change of look is checked by the text snapshots the tests leave, not by opening the window and taking pictures: the colour and contrast tables, the accessibility tree and the boxes, the scene drawn with no window (`saseon::test`). Its pull request carries the diff of those snapshots and the contrast result, and says what stayed the same and how that was checked.
- Pictures of before and after (a video when it moves) come only at the last comparison: a release pull request, or when the user asks. A script that draws with no window makes those that changed against the base, and only they are uploaded to the pull request itself (`gh pr edit --attach`), never kept in the repository or in a branch of it. A design value is not asked of the user: pick the recommended one, which the user sees at that comparison.
- A change that people or other apps see is written under Unreleased in `CHANGELOG.md` in the same pull request.

## Tests

- Domain rules and `update` come first: plain `#[test]` and proptest, milliseconds, no GPUI, I/O or sleeping. Time is the `now` argument.
- Tests that use testkit fakes or builders live in `crates/<crate>/tests/`: inline unit tests in domain or app cannot use testkit (the dev-dependency cycle builds the crate twice).
- A crate has one test program there, with a name no other crate has: a file, or a folder with a `main.rs` and a module for each subject (`tests/app/main.rs`). Every other file straight in `tests/` is one more program to link after each change. Only testkit has two, the contracts and the architecture test, and `burrow` has none: for a program there cargo links the whole app too, with GPUI's `test-support`, in the place of the app itself. Its tests are beside its code.
- Several computers: the in-memory `Transport`. Each adapter: its own parsing, mapping and error translation, tested beside it. Wire protocol and settings file: insta snapshots, from slice 2. UI: `design/UI.md`.
- Don't mock our own code when a fake is simpler, don't test GPUI itself, don't sleep. End-to-end runs on two real computers happen before a preview tag.
- Try a build on a real Mac only with `cargo xtask dev` (this Mac) or `cargo xtask mac --install [host…]`, which keep one signed `/Applications/Burrow.app` per Mac. Never give a permission to a bare `burrow` or to another copy.

## Dependencies and licences

- Before writing something, look for a maintained crate and judge it on GitHub. The picks, what to avoid and why are in `ARCHITECTURE.md` §5; record yours there with version, date and reason.
- GPUI comes only through saseon, which pins it and re-exports it whole at its root: the chain is `gpui -> saseon -> burrow`. No crate here depends on a GPUI crate (`GPUI_OUTSIDE_SASEON` checks it), and the code says `saseon::div`, `saseon::Window`, `#[saseon::test]`. Never add `gpui`, `gpui-pre` or gpui-kit. Until a release has zed-industries/gpui#427, `[patch.crates-io]` takes every GPUI crate from v0.3.0 and that fix (XIYO/gpui, the table saseon has, which Cargo reads only in the workspace root it builds); the bump in saseon that brings it drops the table here too. Gaps, workarounds and bumping the pin: `ARCHITECTURE.md` §4.
- Burrow 2.0 is GPL-3.0-or-later; `REUSE.toml` records every file's licence.
- Allowed licences, as SPDX ids in `deny.toml`: `MIT`, `Apache-2.0`, `Apache-2.0 WITH LLVM-exception`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Zlib`, `MPL-2.0`, `Unicode-3.0`, `CC0-1.0`, `Unlicense`, `BSL-1.0`, `GPL-3.0-or-later`; fonts `OFL-1.1`. A new id is a licence decision: ask the user.
- Code in the history before `983cd226` is GPL-2.0-only. Do not copy code from that history. Ask before copying GPL-3.0-only code (such as oink): it would take away the "or later". Reuse lan-mouse (GPL-3.0-or-later) and MIT projects with their notices.

# Don't

- Redo the research. The picks stand until one fails in practice; then record why and what replaces it.
- Build ahead: no crate, port, layer, slice or check before the slice that needs it. The look of the screens is the one exception (above), and it still never shows invented data or fakes behaviour.
- Redesign. Port the Svelte draft. Don't reorganise it or grow `design/gpui`, unless the user asks or a GPUI feature must be proven first.
- Hide an exit code behind a pipe such as `| tail`.
- Put private material in this public repository: chat quotes, content from private repositories, credentials. Write decisions in your own words.
