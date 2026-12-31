# Build and test

Every developer task is `cargo xtask` and a word. `cargo xtask` alone says what each takes. The first four are the same in
all our repositories and come from [jeopseon-tasks](https://github.com/bunny-holes/jeopseon). The steps of the others
are in Rust in `crates/xtask`.

| Command | What it does |
| --- | --- |
| `cargo xtask check` | runs Clippy on the code and its tests |
| `cargo xtask test` | runs the tests |
| `cargo xtask verify` | runs rustfmt, cargo-deny, Clippy and the tests: the one check before a commit |
| `cargo xtask clean` | deletes everything cargo built; the finished app, homepage and pictures stay |
| `cargo xtask dev` | opens this build of Burrow on this computer |
| `cargo xtask desktop` | builds Burrow for this computer, and puts it in place with `--install` |
| `cargo xtask mac` | builds `Burrow.app`, and puts it on this Mac and others with `--install` |
| `cargo xtask dist` | makes the release package for this platform |
| `cargo xtask site` | checks and builds the homepage and these guides |
| `cargo xtask compare` | puts pictures of the app beside the draft's |

Nothing is installed or published unless you ask for it. What a command makes replaces the one before only once it is
whole.

What was built stays in `target` for the next command, about 5 GB. After each command, what no command uses any more is
removed, so the folder does not grow and you need not delete it. A cargo command of your own, with another choice of
crates, builds the dependencies a second time, with other features.

## Rust app

Use Git to check out `main` and rustup to install the toolchain in `rust-toolchain.toml`.
For the workspace checks, install cargo-nextest and cargo-deny. The Ubuntu CI job also installs
`libxkbcommon-x11-dev`, `libwayland-dev`, `libx11-xcb-dev` and `libfontconfig-dev` for GPUI.
CI runs the checks on Linux and Windows, but Burrow does not support Linux yet.

```sh
git clone --branch main https://github.com/bunny-holes/burrow.git
cd burrow
cargo xtask dev
```

On a Mac without the team's Developer ID this opens Burrow only to look at: macOS keeps no permission to use the
mouse and keyboard for it. With the Developer ID it installs Burrow first, as below.
On Windows, install [the service](install.md) of the same build too.
Run `git rev-parse HEAD` on both computers to check that they use the same commit.

Debug and release builds share this computer's identity key, desk and permissions. For more detailed
[logs](diagnostics.md), set `BURROW_LOG` when you run either build.

To inspect the UI with sample data, use the debug build's Library. It skips the core and leaves the identity key alone.

```sh
cargo xtask dev --library
```

## Try a build on a Mac

macOS gives Accessibility and Input Monitoring to the app that asks for them. Burrow keeps them from one build
to the next only as one `/Applications/Burrow.app` signed with the team's Developer ID. Try every build on a
real Mac with these commands, and never give a permission to a bare `burrow` or to another copy.

```sh
cargo xtask dev                                   # this Mac
cargo xtask mac --install studio laptop           # this Mac and each host over ssh
cargo xtask mac --install --dry-run studio        # build and sign, then only print what it would do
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
`FN2KZ2J47B`. Without one nothing is installed. `cargo xtask mac` alone leaves the signed app in `target/Burrow.app` and
prints its path. Without the Developer ID it signs ad hoc, and macOS asks for the permissions again after every build.

## Signing automatic updates

The macOS distribution bundle carries the full release number in `Contents/Resources/Burrow.version`.
On Windows x64, only the installed program under Program Files can update itself.
The release workflow builds it with the repository variable `BURROW_UPDATE_PUBLIC_KEY` (the 32-byte
Ed25519 public key in lowercase hex). Without the embedded key the app never checks for updates.

The publishing job uses the matching Actions secret `BURROW_UPDATE_PRIVATE_KEY` (an Ed25519 private key
in PEM format). It signs both SHA-256 lines in `sums.txt`, including the ZIP and EXE names and the final newline,
then appends the signature in a comment. Burrow verifies the signature and the file digest before use.
On macOS it checks the bundle identifier, code signature and version. On Windows it checks the EXE version
and prepares a matching terminal copy before replacing both programs. The publishing job takes the Windows x64 EXE
and Apple silicon ZIP from separate runs of `cargo xtask dist`.
Keep the signing key out of the repository and the build job. Changing keys requires a transition
release signed with the previous key or a manual installation.

## Checks

```sh
cargo xtask verify                     # rustfmt, cargo-deny, Clippy and the workspace tests
cargo xtask verify --all               # and the tests that need an OS or a network
cargo xtask check -p burrow-net        # Clippy on one crate
cargo xtask test -p burrow-net         # the tests of one crate
cargo xtask test -- a_part_of_a_name   # the tests with this in their name
reuse lint
```

Use a test environment for `--all`, because clipboard tests can replace the system clipboard. The tests that share the
clipboard, the pointer or the network of the computer run one at a time (`.config/nextest.toml`).
See [AGENTS.md](../AGENTS.md) for the checks that apply to a change.

## Homepage and draft

Use Node.js, pnpm, an authenticated GitHub CLI (`gh`) with read access to the public
repository and Python 3 for the local server. Run these from the repository root.

```sh
cargo xtask site
python3 -m http.server --bind 127.0.0.1 --directory target/site 8000
```

Open the local server at port 8000. The command uses `gh release list` to select the latest
stable 2.x release, falling back to a numbered preview only if no stable release exists. It reads the assets with
`gh release view` and saves the result in `target/releases.json` outside the site. A stable release must provide
the Apple silicon ZIP, the Windows x64 EXE and `sums.txt`. Missing metadata or an unexpected asset stops the build.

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

For a release of the website, `cargo xtask site --deploy` runs the same checks and publishes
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
