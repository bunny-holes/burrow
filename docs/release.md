# Releases

## Burrow 2.0 previews

Develop Burrow on `main`. Tag previews `v2.0.0-next.N` and publish them as GitHub pre-releases.
The workspace version identifies a source build even before a preview is available.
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

Use the reviewed commit on `main`. Set the workspace version and lockfile to the intended
preview before tagging. On an Apple silicon Mac the following commands reproduce the files
without publishing them, signed ad hoc as the workflow signs them.

```sh
pkgid=$(cargo pkgid --locked -p burrow)
version=${pkgid##*[#@]}
bundle=$(cargo xtask bundle --release --ad-hoc)
cd target/release
archive="burrow-$version-macos-arm64.zip"
ditto -c -k --keepParent "$bundle" "$archive"
shasum -a 256 "$archive" > sums.txt
```

After the release checks, pushing the matching `v2.0.0-next.N` tag triggers
`.github/workflows/preview.yml`. It checks that the commit belongs to `main`, the package
version matches and the runner is arm64. It builds the same ZIP and checksums on macOS.
The bundle is unsigned for distribution. `cargo xtask bundle --ad-hoc` applies an ad hoc signature
only, without Developer ID signing or Apple notarization.

The workflow uses only the repository's built-in GitHub token. It attaches both files
with `gh release create --verify-tag --prerelease --latest=false`. Verify that the preview
is a pre-release and does not have the Latest label. Rebuild the website to list the files.
On Windows and Linux, [build from source](build.md).
