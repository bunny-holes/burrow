# Notices, Log and Debug

## Notices

When the window is active, look in its upper right corner. When another app is in front, check
system notifications. Burrow reports nearby computers, connections and disconnections, oversized
clipboard copies, pairing requests and ended pairings. A pairing request opens a dialog.
Crossing a screen edge is quiet.

## Toolbar and Debug

The **Connected** count compares connected computers with the others on the desk. **Latency**
shows the slowest current round trip. To see which connection that is, press the pulse icon in
the footer. Press it again to close the floating Debug window.

- Each connection has a graph and its most recent round trip in milliseconds. A dash can mean
  a measurement is still pending.
- `tls` shows the key exchange and `port` the selected port. The fingerprint belongs to this computer.
- `clip` shows the last clipboard source and size. Some fields, including `rev`, have no live value.

## Log

The Log tab has no live lines yet. Burrow writes diagnostics to standard error. On macOS, Burrow.app also
writes them to `~/Library/Logs/Burrow/burrow.log`, which Console lists under Log Reports. Each start begins
a new file and keeps the one before as `burrow.previous.log`. The default level is `info`. To include more
network detail in a POSIX shell, run

```sh
BURROW_LOG=burrow_net=debug,info cargo run --locked -p burrow
```

On a Mac, `BURROW_LOG=burrow_net=debug,info cargo xtask try` passes the level to the installed app.

Review any excerpt before sharing it. Remove computer names, addresses and local paths.
Keep identity files out of reports.
