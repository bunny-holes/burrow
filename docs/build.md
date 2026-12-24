# Build and test

Every developer task goes through cargo. `cargo xtask` says what each command takes, and the steps are in Rust in
`crates/xtask`.

| Command | What it does |
| --- | --- |
| `cargo dev` | opens this build of Burrow on this computer |
| `cargo desktop` | builds Burrow for this computer, and puts it in place with `--install` |
| `cargo mac` | builds `Burrow.app`, and puts it on this Mac and others with `--install` |
| `cargo verify` | runs rustfmt, cargo-deny, Clippy and the tests |
| `cargo dist` | makes the files of a preview |
| `cargo site` | checks and builds the homepage and these guides |
| `cargo compare` | puts pictures of the app beside the draft's |

Nothing is installed or published unless you ask for it. A command builds in a folder of its own under `target/jobs`
and removes it at the end, also when it fails or you stop it. What it made replaces the one before only once it is
whole.

This is quick with [sccache](https://github.com/mozilla/sccache), which keeps the compiled crates. Without it each
command compiles everything anew. Then, or for checks in quick succession, name a folder that stays, as CI does for its
cache:

```sh
CARGO_TARGET_DIR=target cargo verify
```

## Rust app

Use Git to check out `main` and rustup to install the toolchain in `rust-toolchain.toml`.
For the workspace checks, install cargo-nextest and cargo-deny. The Ubuntu CI job also installs
`libxkbcommon-x11-dev`, `libwayland-dev`, `libx11-xcb-dev` and `libfontconfig-dev` for GPUI.
CI runs the checks on Linux, but Burrow does not support Linux yet.

```sh
git clone --branch main https://github.com/bunny-holes/burrow.git
cd burrow
cargo dev
```

On a Mac without the team's Developer ID this opens Burrow only to look at: macOS keeps no permission to use the
mouse and keyboard for it. With the Developer ID it installs Burrow first, as below.
On Windows, install [the service](install.md) of the same build too.
Run `git rev-parse HEAD` on both computers to check that they use the same commit.

Debug and release builds share this computer's identity key, desk and permissions. For more detailed
[logs](diagnostics.md), set `BURROW_LOG` when you run either build.

To inspect the UI with sample data, use the debug build's Library. It skips the core and leaves the identity key alone.

```sh
cargo dev --library
```

## Try a build on a Mac

macOS gives Accessibility and Input Monitoring to the app that asks for them. Burrow keeps them from one build
to the next only as one `/Applications/Burrow.app` signed with the team's Developer ID. Try every build on a
real Mac with these commands, and never give a permission to a bare `burrow` or to another copy.

```sh
cargo dev                                   # this Mac
cargo mac --install studio laptop           # this Mac and each host over ssh
cargo mac --install --dry-run studio        # build and sign, then only print what it would do
```

Both build and sign Burrow.app (`--release` for the release build), and on each Mac:

- quits Burrow, which lets go of the mouse and keyboard first;
- zips every other copy Spotlight finds with Burrow's bundle id into `~/BurrowBackup/` and removes it, so one
  remains. Builds under a `target` folder stay, and Launch Services forgets them;
- installs the bundle as `/Applications/Burrow.app`, checks its signature and registers it;
- opens it with `open`, so macOS asks for the permissions on Burrow's behalf and not the terminal's or ssh's;
- says which permissions are on, for example `Studio: Input Monitoring: off — allow Burrow in System
  Settings › Privacy & Security › Input Monitoring`.

`--reset-permissions` forgets both permissions for Burrow first, for a clean start. A host is any name
`ssh` logs in to without a password, with its user signed in at the Mac. `BURROW_LOG`, when set, goes to
the opened app. Burrow writes its [log](diagnostics.md) to `~/Library/Logs/Burrow/burrow.log`.

The signing identity is `BURROW_SIGN_IDENTITY` or the keychain's one Developer ID Application of team
`FN2KZ2J47B`. Without one nothing is installed. `cargo mac` alone leaves the signed app in `target/Burrow.app` and
prints its path. Without the Developer ID it signs ad hoc, and macOS asks for the permissions again after every build.

## Checks

```sh
cargo verify                    # rustfmt, cargo-deny, Clippy and the workspace tests
cargo verify --all              # and the tests that need an OS or a network
cargo verify -p burrow-net      # Clippy and the tests of one crate
reuse lint
```

Use a test environment for `--all`, because clipboard tests can replace the system clipboard. It runs those
tests one at a time, so they do not get in each other's way.
See [AGENTS.md](../AGENTS.md) for the checks that apply to a change.

## Homepage and draft

Use Node.js, pnpm, an authenticated GitHub CLI (`gh`) with read access to the public
repository and Python 3 for the local server. Run these from the repository root.

```sh
cargo site
python3 -m http.server --bind 127.0.0.1 --directory target/site 8000
```

Open the local server at port 8000. The command uses `gh release list` to find the most recently published
`v2.0.0-next.N` pre-release. If it finds one, `gh release view` supplies the files for the
download page. Otherwise the page shows how to build from source. The command saves the result
in `target/releases.json` outside the site. For a published preview, the build requires the Apple silicon ZIP
and `sums.txt`. Missing metadata, a mismatched tag or an unexpected asset stops the build.

The command installs both lockfiles before checking the site. `site/src/lib/draft.ts` imports
the Svelte components directly from `design/src/lib` so the static pages and the interactive
draft always use the same revision. Vite deduplicates Svelte so both share the desk context.
Tailwind scans those components. The cover and board take a view box at build time because
there is no browser to measure them. Each still view gets its own draft desk and inert controls.

The site reads the workspace version, draft cover and notes, [concept](../design/CONCEPT.md),
plan, UI guide and saseon colour tables. SvelteKit prerenders the homepage, concept, downloads,
every `docs/*.md` file and the changelog without client scripts. Only the Korean draft at
`/draft/` runs JavaScript. The command checks the built pages, examples and links before
assembling `target/site`.

[Paraglide JS](https://paraglidejs.com/sveltekit) 3.5.1 (MIT) compiles `site/messages/en.json`
and `ko.json`. The URL alone selects English or Korean under `/ko/`. The language link on each
page lets the prerenderer discover its counterpart. Keep the same keys in both files. Update
`docs/ko/` and `design/CONCEPT.ko.md` with their English sources. Each translated heading
names the original in a Markdown comment so the build can check order. The changelog remains
in English in both languages.

For a release of the website, `cargo site --deploy` runs the same checks and publishes
the static files to [burrow.xiyo.dev](https://burrow.xiyo.dev) with Wrangler via `vpx`.
Without `--deploy` it builds locally.

[Marked](https://github.com/markedjs/marked) 18.4.1 is a maintained MIT-licensed parser with
GitHub-style tables and hooks for resolving repository links and escaping raw HTML at build time.

For a shorter edit cycle, run the following after installation. The draft browser tests use
an installed Google Chrome in headless mode.

```sh
pnpm --dir site check
pnpm --dir site build
pnpm --dir design check
pnpm --dir design build
pnpm --dir design test
```
