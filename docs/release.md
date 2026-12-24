# Releases

## Burrow 2.0 previews

Develop Burrow on `main`. Tag previews `v2.0.0-next.N` and publish them as GitHub pre-releases.
The workspace version identifies a source build even before a preview is available.
Development builds with different protocol numbers cannot connect. For a compatibility break,
follow the migration note in the [changelog](../CHANGELOG.md).

## Before the first preview

Test discovery, connection, input and clipboard sharing on two real Macs.
Use the same revision on both. Try pairing and declining, cross and return through a shared edge,
hold and release a key, copy text, then stop sharing and check that control returns.
Check notifications with the window active and in the background.

The [handoff](../HANDOFF.md) tracks remaining verification and CI work. Follow
[AGENTS.md](../AGENTS.md) for the release checks, including a green CI run before tagging.
The [plan](../design/PLAN.md) describes the preview sequence.

## Make the preview files

Check the workspace and lockfile versions before tagging. Then build the Apple silicon ZIP once on the
branch of the release pull request:

```sh
gh workflow run preview.yml -R bunny-holes/burrow --ref BRANCH
```

`.github/workflows/preview.yml` keeps it as the artifact `preview-arm64` and publishes nothing. It does not
run on pull requests by itself. `cargo xtask bundle --release --ad-hoc` signs the app ad hoc, without
Developer ID signing or Apple notarization. See [Install Burrow](install.md) for the first launch.
On Windows, [build from source](build.md). Linux is not supported yet, so there is no file for it.

After the checks, pushing a `v2.0.0-next.N` tag on the reviewed commit runs the same job.
The tag must match the package version and the commit must belong to `main`. Once the build
passes, only the publish job gets write access. It records the ZIP's SHA-256 digest in `sums.txt`
and uses the repository token to attach both files in one
`gh release create --verify-tag --prerelease --latest=false` call. Verify that the pre-release
has no Latest label and rebuild the website.

When GitHub has no macOS runner free for 15 minutes it cancels the `macos` job, and nothing is published.
Leave the tag where it is and run only that job and the publish job again, in the same run:

```sh
gh run list -R bunny-holes/burrow --workflow preview.yml --branch v2.0.0-next.1
gh run rerun RUN_ID -R bunny-holes/burrow --failed
```

The rerun uses the same commit and tag.
