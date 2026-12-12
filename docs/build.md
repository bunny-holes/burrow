# Build and test

## Rust app

Check out the `next` branch. Use rustup with the toolchain in `rust-toolchain.toml`.
For the workspace checks, install cargo-nextest and cargo-deny. The Ubuntu CI job also installs
`libxkbcommon-x11-dev`, `libwayland-dev`, `libx11-xcb-dev` and `libfontconfig-dev` for GPUI.

```sh
cargo build --locked -p burrow
cargo run --locked -p burrow
```

To inspect the UI with sample data and no core, use the debug build's Library.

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

With Node.js, pnpm and Python 3 installed, run these from the repository root.

```sh
scripts/site.sh
python3 -m http.server --bind 127.0.0.1 --directory target/site 8000
```

Open the local server at port 8000. The site script installs from the lockfiles, checks and builds
the site, then adds the interactive Korean draft at `/draft/`. It has no deployment step.

The homepage reads the workspace version, the draft cover and notes, the plan and the UI guide.
SvelteKit prerenders the homepage, every `docs/*.md` file and the changelog without client scripts.
[Marked](https://github.com/markedjs/marked) 18.4.1 is a maintained MIT-licensed parser with
GitHub-style tables and hooks for resolving repository links and escaping raw HTML at build time.
The interactive draft has its own JavaScript bundle.

For a shorter edit cycle, run the following after installation. The draft browser tests use
an installed Google Chrome in headless mode.

```sh
pnpm --dir site check
pnpm --dir site build
pnpm --dir design check
pnpm --dir design build
pnpm --dir design test
```
