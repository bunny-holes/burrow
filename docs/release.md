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

Check the workspace and lockfile versions before tagging. On a pull request to `main`,
`.github/workflows/preview.yml` produces two artifacts without publishing.

- `preview-arm64` contains the Apple silicon ZIP. `cargo xtask bundle --release --ad-hoc`
  signs the app ad hoc, without Developer ID signing or Apple notarization.
- `preview-x86_64` contains the Linux tarball built on Ubuntu 22.04.
  On Linux, you can open the window, find nearby computers and pair them. Keyboard, mouse and clipboard sharing are not available yet.

The `linux-window` job unpacks the tarball in containers without build tools and runs it with Xvfb
and lavapipe: on Ubuntu 22.04 through Wayland and on Ubuntu 24.04 through X11. Five seconds after
the start it captures the picture, checks that the process still runs and that the power button and
this computer's card are drawn. Inspect the pictures in the `linux-window-wayland` and `linux-window-x11` artifacts. Both keep the
picture and the log when a check fails too. See [Install Burrow](install.md) for launch instructions.
On Windows, [build from source](build.md).

After the checks, pushing a `v2.0.0-next.N` tag on the reviewed commit runs the same jobs.
The tag must match the package version and the commit must belong to `main`. Once both builds
and the window check pass, only the publish job gets write access. It records both SHA-256
digests in `sums.txt` and uses the repository token to attach all three files in one
`gh release create --verify-tag --prerelease --latest=false` call. Verify that the pre-release
has no Latest label and rebuild the website.

When GitHub has no macOS runner free for 15 minutes it cancels the `macos` job, and nothing is published.
Leave the tag where it is and run only that job and the publish job again, in the same run:

```sh
gh run list -R bunny-holes/burrow --workflow preview.yml --branch v2.0.0-next.1
gh run rerun RUN_ID -R bunny-holes/burrow --failed
```

The rerun uses the same commit and keeps the Linux file and the window check that already passed.
