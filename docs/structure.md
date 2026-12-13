# How Burrow fits together

The `burrow` binary runs the GPUI window and the core in one process. Each computer can listen
and connect. A pair has one computer that arranges its cards, while either computer can supply input.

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
| `burrow-domain` | Desk, shelf, pairing values, edges and input |
| `burrow-app` | State transitions, effects, ports and core loop |
| `burrow-discovery`, `burrow-net` | Nearby discovery through jeopseon and QUIC connections with TLS |
| `burrow-input`, `burrow-clipboard` | System input and text clipboard |
| `burrow-store` | Saved desk and identity |
| `burrow-ui` | GPUI screens, views and notifications, drawn with saseon |
| `burrow-testkit` | Fakes, contract suites and architecture tests |
| `burrow` | Entry point, adapter wiring, runtime and clock |

See the [architecture notes](../design/ARCHITECTURE.md) for dependency choices and
[UI notes](../design/UI.md) for the screen and view boundaries.
