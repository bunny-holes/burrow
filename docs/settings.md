# Settings

Open the gear tab to see the three settings groups. The current Rust build draws these controls
in their empty or off states. They are disabled. In particular, **an off-looking clipboard switch
does not mean clipboard sharing is off**.

| Group | Current behaviour |
| --- | --- |
| Network | Burrow selects an available UDP port from 24800–24809 and advertises it through mDNS. Read the selected port in the toolbar or Debug. |
| Switching screens | The [desk layout](desk.md) determines which edges connect. Edge delay, double tap, relative movement and Scroll Lock controls are unavailable. |
| Clipboard | [Text sharing](clipboard.md) and oversized-copy notices are active during sharing on supported platforms. |

## What survives a restart

Burrow keeps the desk in `desk.toml` and its private identity in `identity.key` in the app data folder.
The startup log shows the folder. Debug builds use `burrow.dev` and release builds use `burrow`.
Switching builds can therefore present a different desk and fingerprint.

Keep the identity file private. Use the shelf's [Undo action](pairing.md) to end a pairing.
Stopping sharing keeps the saved desk.
