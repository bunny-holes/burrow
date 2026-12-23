# Build and test

## Rust app

Use Git to check out `main` and rustup to install the toolchain in `rust-toolchain.toml`.
For the workspace checks, install cargo-nextest and cargo-deny. The Ubuntu CI job also installs
`libxkbcommon-x11-dev`, `libwayland-dev`, `libx11-xcb-dev` and `libfontconfig-dev` for GPUI.
CI runs the checks on Linux, but Burrow does not support Linux yet.

```sh
git clone --branch main https://github.com/bunny-holes/burrow.git
cd burrow
cargo build --locked -p burrow
cargo run --locked -p burrow
```

On macOS, run Burrow this way only to look at it. To use the mouse and keyboard, try it as below.
Run `git rev-parse HEAD` on both computers to check that they use the same commit.

Debug and release builds share this computer's identity key, desk and permissions. For more detailed
[logs](diagnostics.md), set `BURROW_LOG` when you run either build.

To inspect the UI with sample data, use the debug build's Library. It skips the core and leaves the identity key alone.

```sh
cargo run --locked -p burrow -- --library
```

## Try a build on a Mac

macOS gives Accessibility and Input Monitoring to the app that asks for them. Burrow keeps them from one build
to the next only as one `/Applications/Burrow.app` signed with the team's Developer ID. Try every build on a
real Mac with this command, and never give a permission to `target/debug/burrow` or to another copy.

```sh
cargo xtask try                    # this Mac
cargo xtask try studio laptop      # this Mac and each host over ssh
cargo xtask try --dry-run studio   # build and sign, then only print what it would do
```

The command builds and signs `target/debug/Burrow.app` (`--release` for the release build), and on each Mac:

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
`FN2KZ2J47B`. Without one the command stops; it never installs an ad hoc build. `cargo xtask bundle` builds
and signs the bundle alone and prints its path. The preview workflow uses `cargo xtask bundle --release --ad-hoc`.

## Checks

```sh
cargo xtask check
cargo nextest run --workspace --locked --run-ignored only --test-threads 1
reuse lint
```

The first command runs formatting, Clippy, workspace tests and cargo-deny. The second command runs
tests that need an OS or network. Use a test environment because clipboard tests can replace
the system clipboard. Running them serially keeps them from interfering with each other.
See [AGENTS.md](../AGENTS.md) for the checks that apply to a change.

## Homepage and draft

Use Node.js, pnpm, an authenticated GitHub CLI (`gh`) with read access to the public
repository and Python 3 for the local server. Run these from the repository root.

```sh
scripts/site.sh
python3 -m http.server --bind 127.0.0.1 --directory target/site 8000
```

Open the local server at port 8000. The script uses `gh release list` to find the most recently published
`v2.0.0-next.N` pre-release. If it finds one, `gh release view` supplies the files for the
download page. Otherwise the page shows how to build from source. The script saves the result
in `target/releases.json` outside the site. For a published preview, the build requires the Apple silicon ZIP
and `sums.txt`. Missing metadata, a mismatched tag or an unexpected asset stops the build.

The script installs both lockfiles before checking the site. `site/src/lib/draft.ts` imports
the Svelte components directly from `design/src/lib` so the static pages and the interactive
draft always use the same revision. Vite deduplicates Svelte so both share the desk context.
Tailwind scans those components. The cover and board take a view box at build time because
there is no browser to measure them. Each still view gets its own draft desk and inert controls.

The site reads the workspace version, draft cover and notes, [concept](../design/CONCEPT.md),
plan, UI guide and saseon colour tables. SvelteKit prerenders the homepage, concept, downloads,
every `docs/*.md` file and the changelog without client scripts. Only the Korean draft at
`/draft/` runs JavaScript. The script checks the built pages, examples and links before
assembling `target/site`.

[Paraglide JS](https://paraglidejs.com/sveltekit) 3.5.1 (MIT) compiles `site/messages/en.json`
and `ko.json`. The URL alone selects English or Korean under `/ko/`. The language link on each
page lets the prerenderer discover its counterpart. Keep the same keys in both files. Update
`docs/ko/` and `design/CONCEPT.ko.md` with their English sources. Each translated heading
names the original in a Markdown comment so the build can check order. The changelog remains
in English in both languages.

For a release of the website, `scripts/site.sh deploy` runs the same checks and publishes
the static files to [burrow.xiyo.dev](https://burrow.xiyo.dev) with Wrangler via `vpx`.
Without that argument the script builds locally.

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
