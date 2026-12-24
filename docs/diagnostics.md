# Notices, Log and Debug

## Notices

When the window is active, look in its upper right corner. When another app is in front, check
system notifications. Burrow reports nearby computers, connections and disconnections, oversized
clipboard copies, pairing requests and ended pairings. A pairing request opens a dialog.
Crossing a screen edge is quiet.

What several computers do within three seconds is one notice. A computer is reported as found nearby
once while Burrow runs, and a connection that is back within ten seconds is not reported at all.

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
BURROW_LOG=burrow_net=debug,info cargo xtask dev
```

On a Mac this passes the level to the app it installs and opens.

On Windows, Burrow opens no console window. It also writes the log to
`%LOCALAPPDATA%\Burrow\logs\burrow.log` and keeps the previous run's log as `burrow.previous.log` there.
An error that stops Burrow at start is in that file too. To follow the log while Burrow runs, use PowerShell.

```powershell
Get-Content -Wait "$env:LOCALAPPDATA\Burrow\logs\burrow.log"
```

To set the level there, set `BURROW_LOG` before you start Burrow, for example
`$env:BURROW_LOG = "burrow_net=debug,info"`.

On Windows the service and the core it runs have no terminal. They write `service.log` and `core.log` in
`%ProgramData%\io.github.bunny-holes.burrow`, which an administrator can read. A file past 4 MiB is kept as
`<name>.old` the next time the process starts. To change the level, set `BURROW_LOG` as a system environment variable
and restart the service (`Restart-Service Burrow`).

Review any excerpt before sharing it. Remove computer names, addresses and local paths.
Keep identity files out of reports.
