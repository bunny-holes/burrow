# How Burrow fits together

On macOS and Linux the `burrow` binary runs the GPUI window and the core in one process. On Windows the same binary
runs in three roles: the service **Burrow** supervises; it starts the core as SYSTEM in the session on the computer's
own screen; and `burrow` opens the window in the session of whoever starts it, at the screen or over Remote Desktop. The
window talks to the core over a local pipe, and goes on with the next core when the screen moves to another session.
Only what the window shows and what the user does in it cross the pipe. Each computer can listen and connect. A pair has one computer that arranges its cards, while either computer can supply input.

## Follow a placement

1. On Desk, **Place** starts a local choice of cells. Picking a cell sends `Msg::Place` to the core.
2. `burrow-app` reads the message in `run`. It passes the current time and state to `update`.
   The desk in `burrow-domain` decides whether the cell can take that computer.
3. Effects describe the work for adapters. For pairing, the transport carries the request.
   After acceptance, the store keeps the desk.
4. When state changes, the presenter receives a snapshot. The desk screen translates it into
   values the view can draw.

## Find the code

| Crate | Responsibility |
| --- | --- |
| `burrow-domain` | Places, desk, shelf, pairing values, edges and input |
| `burrow-app` | State transitions, effects, ports and core loop |
| `burrow-network` | Which network this computer is on, as a hash of its router, through jeopseon |
| `burrow-discovery`, `burrow-net` | Nearby discovery through jeopseon and QUIC connections with TLS |
| `burrow-input`, `burrow-clipboard` | System input, and clipboard text and pictures |
| `burrow-remote-desktop` | Whether Windows takes Remote Desktop connections, and turning it on |
| `burrow-rdp` | The screen of another computer over Remote Desktop, and the certificate this one's shows |
| `burrow-store` | Saved desk and identity |
| `burrow-ui` | GPUI screens, views and notifications, drawn with saseon |
| `burrow-pipe` | The core's presenter and notifier when its window is in another process, and the window's end |
| `burrow-service` | The Windows service: which session runs the core, restarts, install and removal |
| `burrow-testkit` | Fakes, contract suites and architecture tests |
| `burrow` | Entry point, commands, adapter wiring, runtime, clock and logs |

See the [architecture notes](../design/ARCHITECTURE.md) for dependency choices and
[UI notes](../design/UI.md) for the screen and view boundaries.
