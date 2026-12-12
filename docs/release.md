# Releases

## Stable and preview channels

| Channel | Source | Distribution |
| --- | --- | --- |
| Stable 1.x | `main`, with source at `v1.*` tags | Existing [releases](https://github.com/bunny-holes/burrow/releases) remain available. |
| 2.0 previews | `next`, tagged `v2.0.0-next.N` | GitHub pre-releases only. Keep Latest, winget and Homebrew on stable. |
| 2.0.0 | `next` becomes `main` when 2.0.0 ships | The Rust app becomes the stable line. |

The workspace version identifies the source build. Check the releases page for published packages.
Development builds with different protocol numbers cannot connect. For a compatibility break,
follow the migration note in the [changelog](../CHANGELOG.md).

## Before the first preview

Discovery, connection, input and clipboard sharing need a run on two real computers.
Use the same revision on both. Try pairing and declining, cross and return through a shared edge,
hold and release a key, copy text, then stop sharing and check that control returns.
Check notifications with the window active and in the background.

The [handoff](../HANDOFF.md) tracks remaining verification and CI work. Follow
[AGENTS.md](../AGENTS.md) for the release checks, including re-enabling CI before tagging.
The [plan](../design/PLAN.md) describes the preview sequence.

## Make the preview files

Use the reviewed commit on `next`. Set the workspace version and lockfile to the intended
preview before tagging. On an Apple silicon Mac the following commands reproduce the files
without publishing them. Leave `BURROW_SIGN_IDENTITY` unset.

```sh
pkgid=$(cargo pkgid --locked -p burrow)
version=${pkgid##*[#@]}
bundle=$(scripts/bundle-macos.sh --release)
cd target/release
archive="burrow-$version-macos-arm64.zip"
ditto -c -k --keepParent "$bundle" "$archive"
shasum -a 256 "$archive" > sums.txt
```

After the release checks, pushing the matching `v2.0.0-next.N` tag triggers
`.github/workflows/preview.yml`. It checks that the commit belongs to `next`, the package
version matches and the runner is arm64. It builds the same ZIP and checksums on macOS.
The bundle is unsigned for distribution. The script applies an ad hoc signature only,
without Developer ID signing or Apple notarization.

The workflow uses only the repository's built-in GitHub token. It attaches both files
with `gh release create --verify-tag --prerelease --latest=false`. Check that Latest
still points to 1.x and rebuild the website to include the preview. Windows and Linux
previews remain [source builds](build.md).
