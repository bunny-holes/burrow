# Build and test

## Rust app

Use Git to check out `main` and rustup to install the toolchain in `rust-toolchain.toml`.
For the workspace checks, install cargo-nextest and cargo-deny. The Ubuntu CI job also installs
`libxkbcommon-x11-dev`, `libwayland-dev`, `libx11-xcb-dev` and `libfontconfig-dev` for GPUI.

```sh
git clone --branch main https://github.com/bunny-holes/burrow.git
cd burrow
cargo build --locked -p burrow
cargo run --locked -p burrow
```

Run `git rev-parse HEAD` on both computers to check that they use the same commit.

Debug and release builds share this computer's identity key, desk and permissions. For more detailed
[logs](diagnostics.md), set `BURROW_LOG` when you run either build.

To inspect the UI with sample data, use the debug build's Library. It skips the core and leaves the identity key alone.

```sh
cargo run --locked -p burrow -- --library
```

On macOS, build and open the debug bundle for system notifications.

```sh
scripts/bundle-macos.sh
open target/debug/Burrow.app
```

The script signs ad hoc by default. Set `BURROW_SIGN_IDENTITY` to a local signing identity
to keep permissions across rebuilds. The script also accepts `--release`.

## Checks

```sh
scripts/check.sh
cargo nextest run --workspace --locked --run-ignored only --test-threads 1
reuse lint
```

The script runs formatting, Clippy, workspace tests and cargo-deny. The second command runs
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
in `target/releases.json` outside the site. Missing metadata, a mismatched tag or an unknown
asset stops the build.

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
