# `burrow-ui`: Feature-Sliced Design 2.1

Read this before touching `burrow-ui`. The rules for the core are in `AGENTS.md`; the reasons are in `ARCHITECTURE.md` §2.

## Layers

FSD v2.1 (https://feature-sliced.design) organises `burrow-ui` only. Its layers are the crate's top-level modules, top to bottom:

| Layer      | Holds                                                                                                                                                                                                                                                                                                              |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `app`      | Segments named by purpose: `window` (opening and setting up the window), `theme`, `keymap`, `tray`, `notifier` (the `Presenter` and `Notifier` adapters), `root` (the root view), `library` (debug builds only)                                                                                                    |
| `pages`    | One slice per screen: `desk`, `settings`, `log`, `debug` (the user-facing debug window, `PLAN.md` §5)                                                                                                                                                                                                              |
| `widgets`  | A self-contained block that two or more slices above use                                                                                                                                                                                                                                                           |
| `features` | Something the user does, used by two or more slices above                                                                                                                                                                                                                                                          |
| `entities` | How one business thing looks, where several slices show it                                                                                                                                                                                                                                                         |
| `shared`   | Burrow's own only: the logo and its colours, the pictures of the places' marks, how a round trip reads. Everything without business words (theme tokens, fonts, drawing, icons, every control, the window's frame, strip and keys) is the `saseon` crate's (bunny-holes/saseon): Burrow draws nothing saseon lacks |

- `widgets`, `features` and `entities` exist only once the ladder below sends code there.
- A slice imports only from layers strictly below its own. Slices on the same layer never import each other. `app` and `shared` have no slices, and their segments may use each other.
- Outside its own slice, code is named by its full `crate::layer::slice` path, never through `super::`.
- FSD's `entities` layer is not GPUI's `Entity<T>`.

## Slices, segments, files

- A slice is a module file such as `pages/desk.rs`. It declares its segments as private modules and re-exports what other slices or the Library use (`pub(crate) use ui::DeskScreen;`), so Rust privacy blocks reaching inside it. No glob re-exports, and none at a layer's root. `shared` has no index: use its parts by full path (`crate::shared::logo::logo`), and saseon's the same way (`saseon::switch::Switch`).
- Segments are named by purpose: `ui` (Views and Screens), `model` (this slice's view state that outlives one view), `api` (presentation transforms and the `Msg` the slice sends), `lib` (pure helpers), `config` (constants). Never `components`, `types`, `utils` or `helpers`.
- One View or Screen per file, named after it (`shelf_view.rs` holds `ShelfView`). Its State and Actions live in the same file.

## Roles

| Role                   | Is                                                                                                                                                                                                                                                                                                                        | Never                                                                                     |
| ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| `…View`                | A GPUI `RenderOnce` that draws from plain values and reports input through callbacks. A View a Screen binds takes them as `…State` and `…Actions`; a `shared` View takes them as its own fields, builder style. It renders with stub values alone. Look-only state (hover, open, focus) may use `window.use_keyed_state`. | Uses `burrow_app` or the slice's `api` (`burrow_domain` value types such as ids are fine) |
| `…Screen`              | A GPUI `Render` entity that binds one View to the core: it builds the State through `api`, turns the Actions into `Msg`, and owns view-only state and task lifetimes. Only in `app`, `pages` and `widgets`.                                                                                                               | Holds a business rule, or draws anything but its View                                     |
| Presentation transform | `fn …_state(&Snapshot) -> …State` in `api`, a pure function                                                                                                                                                                                                                                                               | Touches GPUI or I/O                                                                       |

- Wanting a Screen in `entities` means the thing is a widget.
- When a Screen grows logic, the rule moves to `burrow-app` and the view state to the slice's `model`.

## Where code is born, and when it moves

1. It is born in the page that uses it. Much of it never leaves.
2. It moves down only when a second slice uses it. How one business thing looks goes to `entities`; something the user does goes to `features`; a self-contained block goes to `widgets`. A part with no business words (in its name, fields, the types it uses, or default text: its words are required fields) is not born here at all: it is made in saseon, generic and with its tests, merged into saseon's `main` and taken here with `cargo update -p saseon`, since Burrow draws nothing saseon lacks (`AGENTS.md`). `shared` keeps only Burrow's own.
3. When unsure, it goes to the higher layer (`widgets`).
4. When its users drop to one, it moves back up in the next change that touches it. Users are distinct slices on higher layers; `app` counts as one, the Library as none.

Before making a View, look in the Library, then `rg`. If one exists, use it; if it falls short, add a variant; make a new one only when neither works. The second hand-made copy of a pattern is the moment to promote it.

## Where state lives

Ask from the top; the first yes decides.

1. Shared with other computers, saved, or decided by a rule: `burrow-app` `State` (saved through `Store`).
2. A fact only the UI knows that the core decides on (is the window active): sent as a `Msg`, kept in `State`.
3. The current page and the theme: the `app` layer.
4. A slice's view state that outlives one view (a panel left open, a scroll position): that slice's `model`.
5. How one view looks right now (hover, drag ghost, open menu): the Screen's fields or the View's keyed state.

## Look

- Colours, sizes and fonts come from saseon's theme tokens (`saseon::theme`). Outside `shared/theme.rs`, which holds only Burrow's own logo colours, gpui colour constructors (`rgb`, `rgba`, `hsla`, `opaque_grey`, `black`, `white`, `red`, `green`, `blue`, `yellow`, `transparent_black`, `transparent_white`) and `Rgba { … }` / `Hsla { … }` literals are violations.
- Every look is saseon's, by name: one of its parts, or `saseon::ThemeStyled` on a box of Burrow's own (`fill`, `tone`, `step`, `rule`, `faint`, and `gap_by` and `pad` by a `Space`). GPUI's methods that give a look by a value (`bg`, `text_size`, `border_1`, `opacity`, `hover`, …), drawing by hand and a control made by hand are violations. How a box is laid out, its size and its place, is Burrow's. Only `shared/logo.rs` draws.
- Light and dark are switched in `app::theme` only.
- The Library (`app::library`, debug builds, `--library`) is this app's stories: every saseon and `shared` View in all its states, and every slice View in the states it can be in (an empty, a full and an offline shelf).
- Porting `design/gpui`: theme, draw, assets and the window's chrome go to saseon; opening the window (`saseon::open_window`) to `app::window`; the tray to `app::tray`; the Library to `app::library`; the prototype's part functions become `RenderOnce` Views when ported; everything else starts in the page that uses it.

## Porting the draft

The draft says what each screen holds and does, saseon how its parts look, and the screens come before the features behind them (decided 2026-12-10 and 2026-12-25, #64).

- What is ported: the draft's app window, `AppWindow.svelte` and everything it holds (title bar, toolbar, tabs, the Desk, Settings and Log panels, notice, toast, footer, debug window, ask dialog). Not the showcase around it in `routes/+page.svelte` (heading, demo buttons, symbol table, notes) and not the `lab` route.
- What stands where, in which order, words, icons and states, and what each control does come from the draft. How a part looks, its size, its face, its lines, its spacing inside and its motion, is saseon's even where the draft differs: the run button is 36px and not 48, a notice stays five seconds and not four. Where a part of saseon falls short of what the draft needs, saseon gets it first. The window is the size of the draft's window on a 1600-pixel-wide page. Anything else that differs is a bug, unless GPUI cannot draw it: then the gap goes in `ARCHITECTURE.md` §4 with the closest look GPUI can draw. A design value is not asked of the user: the step picks the recommended one, and the user sees it at the last comparison.
- What cannot be undone takes saseon's danger look (`ButtonVariants::danger`, `AlertDialog::ok_variant`): the inspector's trash button and the question asked before a computer is removed or its pairing ends, and their Library stories. The draft draws them as plain commands; this difference from the draft is meant (2026-12-14, #103). The pairing dialog's **Replace the old one** is a checkbox and stays plain: saseon has no danger look for one.
- No invented data. The draft's sample computers, addresses and latencies live only in Library stories. A Screen shows what the snapshot has; where the core has no such fact yet, the View is in the draft's empty or stopped state (no computers, `—` for a value, the run button off).
- A control whose action has not come yet is drawn as the draft draws it and does nothing: no `Msg`, no focus, no hover change, and AccessKit reports it disabled. `HANDOFF.md` lists these controls, and the slice that brings the action wires them. Switching tabs is the `app` layer's current page, so it works from the start.
- Every View gets Library stories in the states the draft shows, with the draft's sample data.
- Text snapshots: a change of look is checked by the snapshots the tests keep, not by opening the window or taking pictures (decided 2026-12-11). Every Library story keeps its accessibility tree and boxes, and its scene in light and dark drawn with no GPU and no window (`app/library/story_snapshots.rs`). One with a window's keys keeps them for a Mac and for the other systems, whichever one the test runs on, so none falls behind. The boxes of the real window, its stops for Tab and what each key does are in `app/window.rs`; the pairs of colours Burrow picks on saseon's tokens keep their contrast table (`app/theme/contrast.rs`). The formats are `saseon::test`'s, kept with insta in `snapshots/` beside each test. A step that ports or changes a part adds or updates its story, and its pull request carries the diff of the snapshots and the contrast result, and says what stayed the same and how that was checked. A pair under its contrast need is fixed, or listed in the test with the reason and an issue.
- Pictures only at the last comparison: a release pull request, or when the user asks. `cargo xtask compare` draws every Library story alone with no window (`HeadlessAppContext`, the ignored macOS test `story_pictures`: Metal and CoreText at scale 2), starts the draft with `vp dev` in `design/` and opens its scene `app` (the desk without places and computers elsewhere, until the app has them), captures the draft's parts by `data-anchor` with Playwright at device scale 2, and puts each pair on its `PAIRS` list side by side in `target/ui-compare/side/`. Only the pictures that changed against the base go into the pull request, uploaded to it, and every difference from the draft found there is fixed or recorded. A step that ports a part still adds its shot and its pair, so the last comparison has them. Captures stay under `target/` and are never committed.
- Numbers against the draft (the draft's sizes and computed styles measured with Playwright, beside GPUI's boxes) are a job of their own: when it is large, an issue is opened for it instead of doing it in a step.
- The draft's screen tests in `routes/page.svelte.spec.ts` (state shows as the right text and name, nothing moves) are ported with the part they test.

## Tests

| What                      | Test                                                                                                                                                                                  | Tool                  |
| ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------- |
| Presentation transforms   | Required: snapshot in, State out                                                                                                                                                      | `#[test]`, no GPUI    |
| saseon and `shared` Views | Required: every state in the Library, rendered by one test (saseon's tests live in saseon)                                                                                            | `#[saseon::test]`     |
| Slice Views               | Their states in the Library                                                                                                                                                           | Library               |
| Screens                   | No logic, so only: a click sends the right `Msg`, state shows as the right text and accessible name, and nothing moves (`debug_bounds`; port `design/src/routes/page.svelte.spec.ts`) | `VisualTestContext`   |
| Look                      | Required: every Library story's accessibility tree and boxes, and its scene in light and dark; the contrast table of the pairs Burrow picks. Text snapshots, reviewed as diffs        | `saseon::test`, insta |
| Last comparison           | Pictures beside the draft, macOS only, at a release or when asked                                                                                                                     | `HeadlessAppContext`  |

- `saseon` is a dev-dependency with `test-support`, which turns on GPUI's too. `debug_bounds` has values only with that feature in a debug build, so a `None` is a failure.
- The default test platform measures no text. A test that depends on text width builds its context with `TestAppContext::build_with_text_system` and the bundled fonts.
- A scene is drawn with GPUI's test text system, every letter 0.6em wide and drawn as a block on the baseline, so it says where text stands, in which colour and how many letters, not how they look. A scene has no pointer and no clock: a story that only puts the pointer on another keeps what the pointer shows in its tree and boxes, which are read after the pointer moves and the clock runs.

## Architecture test rules for `burrow-ui`

In `crates/burrow-testkit/tests/architecture/ui_rules.rs`: `LAYER_IMPORT_UPWARD`, `CROSS_SLICE_IMPORT`, `SEGMENT_NOT_PRIVATE`, `CORE_IN_VIEW` (files ending `_view.rs`), `RAW_COLOR_LITERAL` (gpui colour constructors and `Rgba`/`Hsla` literals outside `shared/theme.rs`), `LOOK_OUTSIDE_SASEON` (the methods of GPUI's `Styled` that give a look by a value), `DRAWING_OUTSIDE_SASEON` (`PathBuilder`, `paint_…`, `svg`, `img` and `quad` outside `shared/logo.rs`), `CONTROL_OUTSIDE_SASEON` (a control's accessibility role, `cursor_…`, a focus ring), `WINDOW_FRAME_OUTSIDE_SASEON` (setting up a window's frame by hand, `WindowDecorations`, `WindowBackgroundAppearance`, `app_owns_titlebar_drag`, `setStyleMask`: `saseon::open_window` does it). They are prefix matches on paths, which the full-path rule above makes possible. Reaching inside a slice needs no rule: the compiler refuses it.

The rules read text line by line, not Rust syntax. A comment line is skipped, but a comment after code or a string is read, and a `super::` path is not followed, since the full-path rule keeps it inside one slice. A finding that is not a real use is a bug in the scan: fix the scan.
