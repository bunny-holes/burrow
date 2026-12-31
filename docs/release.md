# Releases

## Stable releases and previews

Develop Burrow on `main` through a pull request. A stable version such as `2.0.0` has the tag
`v2.0.0` and becomes the latest GitHub release. A numbered `v2.0.0-next.N` tag is always a
pre-release and never gets the Latest label. The [changelog](../CHANGELOG.md) covers upgrades
and protocol changes.

## Before tagging

Check the workspace version, lockfile and release notes. Try both computers together with the
same build. Check discovery, pairing and declining, crossing and returning through a shared edge,
releasing held keys, sharing text and pictures, stopping sharing and receiving notifications.
Check that an update releases control and reconnects, and that disabling updates persists.

Build both packages on the release branch without publishing them.

```sh
gh workflow run preview.yml -R bunny-holes/burrow --ref BRANCH
```

The workflow runs `cargo xtask dist` on macOS and Windows. The artifacts are `burrow-macos-arm64`
and `burrow-windows-x64`. The Mac app is ad hoc signed without Apple notarization. The Windows
EXE has no Authenticode signature. See [Install Burrow](install.md) for setup.

## Publish and verify

After CI passes and the pull request is merged, tag the reviewed commit on `main`. The tag
must match the workspace version. The publishing job checks both packages and signs the
[SHA-256 list](build.md) for automatic updates. It publishes the ZIP, EXE and `sums.txt` together.
Verify the release type, hashes, signature and files before publishing the [website](build.md).

If a runner was unavailable, keep the tag and rerun the failed jobs on the same commit.

```sh
gh run list -R bunny-holes/burrow --workflow preview.yml --branch v2.0.0
gh run rerun RUN_ID -R bunny-holes/burrow --failed
```
