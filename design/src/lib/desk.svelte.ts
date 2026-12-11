export type Tab = "layout" | "settings" | "log";
export type Status = "this" | "connected" | "offline";

export interface Machine {
  id: string;
  name: string;
  os: string;
  addr: string;
  fp: string;
  status: Status;
  col: number;
  row: number;
}

export interface Spot {
  col: number;
  row: number;
  /** Where the spot is, said from the computer it touches, e.g. "right of desk-pc". */
  label: string;
}

/** A computer found with mDNS that is not on the desk: waiting, set aside by the user, or just placed. */
export interface Found {
  machine: Machine;
  state: "new" | "ignored" | "placed";
  /** Where it went, once placed, e.g. "right of desk-pc". */
  label?: string;
}

/**
 * The only news the window announces: a computer found nearby, connected, disconnected, or a clipboard too big to
 * share (so pasting here does nothing new). Control moving and the user's own changes are never announced.
 */
export type NoticeKind = "found" | "connected" | "disconnected" | "clipboardTooBig";

export interface Notice {
  kind: NoticeKind;
  /** The computer it is about. */
  id: string;
  name: string;
}

export interface Link {
  key: string;
  from: Machine;
  to: Machine;
  dir: "h" | "v";
  live: boolean;
}

export const COLS = 5;
export const ROWS = 3;
export const TABS: Tab[] = ["layout", "settings", "log"];

/**
 * The ports Burrow uses when the port is automatic: the usual 24800 and the nine above it. Every Burrow listens on
 * the first one that is free; one given only a host name tries them in the same order, one up at a time, so the two
 * meet without anyone typing a port. Over mDNS the port also travels in the service record.
 */
export const PORTS = Array.from({ length: 10 }, (_, i) => 24800 + i);
/** A believable LAN: mostly 2–3 ms with the odd spike. */
const PING = [2, 2, 3, 2, 4, 2, 3, 2, 2, 6, 3, 2];

function sampleMachines(): Machine[] {
  return [
    {
      id: "studio",
      name: "studio-mac",
      os: "macOS 27",
      addr: "192.168.0.12",
      status: "this",
      col: 2,
      row: 1,
      fp: "3F:A1:0C:77:5D:92:E4:18",
    },
    {
      id: "desk",
      name: "desk-pc",
      os: "Windows 11",
      addr: "192.168.0.21",
      status: "connected",
      col: 3,
      row: 1,
      fp: "91:0F:6C:2B:E7:30:A8:5D",
    },
    {
      id: "thinkpad",
      name: "thinkpad",
      os: "Windows 10",
      addr: "192.168.0.34",
      status: "offline",
      col: 1,
      row: 1,
      fp: "5E:B2:47:C9:11:08:FA:63",
    },
  ];
}

function newcomer(id: string, name: string, os: string, addr: string, fp: string): Machine {
  return {
    id,
    name,
    os,
    addr,
    fp,
    status: "connected",
    col: -1,
    row: -1,
  };
}

function sampleFound(): Found[] {
  return [
    {
      machine: newcomer("air", "air-13", "macOS 27", "192.168.0.40", "7C:1E:93:0A:D2:5B:44:E1"),
      state: "new",
    },
    {
      machine: newcomer(
        "surface",
        "surface-7",
        "Windows 11",
        "192.168.0.47",
        "B4:62:0D:F1:38:9A:C7:25",
      ),
      state: "new",
    },
    {
      machine: newcomer(
        "kiosk",
        "kiosk-02",
        "Windows 10",
        "192.168.0.61",
        "E9:05:7A:4C:B3:16:D8:6F",
      ),
      state: "ignored",
    },
  ];
}

/**
 * The state of the mock-up and every rule the screens follow. Screens only read it and call its methods.
 *
 * There is no server and no client. Every Burrow is the same: they share one layout, agree on it when they connect,
 * and whichever computer's own mouse or keyboard is being used is in control. Crossing a screen edge hands control
 * over, in any direction. The screen is the same on every computer; only "this computer" (orange) differs.
 */
export class Desk {
  /** The computer this screen runs on. In the demo it can be switched to look from another one. */
  meId = $state("studio");
  /** The computer whose own mouse and keyboard are being used: it is in control, and its pointer is wherever it went. */
  leadId = $state("studio");
  /**
   * Whether the OS lets Burrow use this computer's mouse and keyboard. macOS asks once, for Accessibility and Input
   * Monitoring; until both are allowed nobody can be in control here, and the toolbar says so where control is shown.
   */
  inputAllowed = $state(true);
  tab = $state<Tab>("layout");
  running = $state(true);
  machines = $state<Machine[]>(sampleMachines());
  /** Computers found with mDNS that are not on the desk. Rows are never dropped: ignoring one only greys it out. */
  found = $state<Found[]>(sampleFound());
  selectedId = $state("desk");
  portAuto = $state(true);
  manualPort = $state(24800);
  /** Ports another program already holds here. In the sample an old Barrier keeps the usual 24800. */
  portsTaken = $state<number[]>([24800]);
  /** Share the clipboard with connected computers. One switch for all of them; there is none per computer. */
  clipboardShared = $state(true);
  /** Say when a clipboard was too big to share. It is the one notice that can repeat, so it is the one with a switch. */
  clipboardTooBigNotice = $state(true);
  removed = $state<Machine | null>(null);
  /**
   * News from outside that the window is announcing, or null: a computer found nearby, connected, disconnected, or
   * a clipboard too big to share.
   * A new object each time, so the same news again starts the notice over. The window clears it when the notice goes.
   * The cursor crossing to another computer happens all the time, so control moving is never news.
   */
  notice = $state<Notice | null>(null);

  me = $derived(this.machines.find((m) => m.status === "this"));
  lead = $derived(this.machines.find((m) => m.id === this.leadId));
  selected = $derived(this.machines.find((m) => m.id === this.selectedId));
  /** Round trips measured on the keep-alive, newest last, per connected computer. The demo replays a fixed pattern. */
  samples = $state<Record<string, number[]>>({
    desk: Array.from({ length: 40 }, (_, i) => PING[i % PING.length]),
    studio: Array.from({ length: 40 }, (_, i) => PING[(i + 5) % PING.length]),
  });
  #tick = 0;
  ping() {
    this.#tick++;
    for (const m of this.machines) {
      if (m.status !== "connected") continue;
      const s = (this.samples[m.id] ??= []);
      s.push(PING[(this.#tick + m.id.length) % PING.length]);
      if (s.length > 40) s.shift();
    }
  }
  latency(id: string): number | null {
    const s = this.samples[id];
    return this.running && s?.length ? s[s.length - 1] : null;
  }
  /** The slowest live link, which is the one you feel. */
  worst = $derived.by(() => {
    const all = this.machines
      .filter((m) => m.status === "connected")
      .map((m) => this.latency(m.id));
    const got = all.filter((v): v is number => v !== null);
    return got.length ? Math.max(...got) : null;
  });
  live = $derived(this.machines.filter((m) => m.status === "connected").length);
  peers = $derived(this.machines.filter((m) => m.status !== "this").length);
  port = $derived(
    this.portAuto ? (PORTS.find((p) => !this.portsTaken.includes(p)) ?? PORTS[0]) : this.manualPort,
  );
  newcomers = $derived(this.found.filter((f) => f.state === "new"));
  spot = $derived.by(() => this.suggestSpot());
  links = $derived.by(() => this.findLinks());

  constructor(init: { me?: string; tab?: Tab } = {}) {
    if (init.me) this.lookFrom(init.me);
    if (init.tab) this.tab = init.tab;
  }

  /** Reads a view name such as "desk-settings" or "log", from the address: index.html?view=desk-settings. */
  static fromView(view: string): Desk {
    const h = view.trim();
    return new Desk({
      me: h.startsWith("desk") ? "desk" : undefined,
      tab: TABS.find((t) => t !== "layout" && h.endsWith(t)) ?? "layout",
    });
  }

  /** The demo's "look from" switch: the same layout, seen on another computer. Only "this computer" moves. */
  lookFrom(id: string): boolean {
    const next = this.machines.find((m) => m.id === id);
    if (!next || next.status === "offline" || next.id === this.meId) return false;
    const prev = this.me;
    if (prev) prev.status = "connected";
    next.status = "this";
    this.meId = id;
    if (this.selectedId === id && prev) this.selectedId = prev.id;
    return true;
  }

  /** Someone picks up another computer's mouse: control goes there. Only a computer that is on can take it. */
  takeControl(id: string): boolean {
    const m = this.machines.find((x) => x.id === id);
    if (!m || m.status === "offline" || id === this.leadId) return false;
    this.leadId = id;
    return true;
  }

  at(col: number, row: number): Machine | undefined {
    return this.machines.find((m) => m.col === col && m.row === row);
  }

  inside(col: number, row: number): boolean {
    return col >= 0 && col < COLS && row >= 0 && row < ROWS;
  }

  neighbours(m: Machine) {
    return {
      left: this.at(m.col - 1, m.row),
      right: this.at(m.col + 1, m.row),
      above: this.at(m.col, m.row - 1),
      below: this.at(m.col, m.row + 1),
    };
  }

  /** The first free cell next to the chain that starts at this computer: right, then left, above, below. */
  suggestSpot(): Spot | null {
    const me = this.me;
    if (!me) return null;
    const dirs: [number, number, string][] = [
      [1, 0, "right of"],
      [-1, 0, "left of"],
      [0, -1, "above"],
      [0, 1, "below"],
    ];
    for (const [dc, dr, word] of dirs) {
      let prev = me;
      for (let c = me.col + dc, r = me.row + dr; this.inside(c, r); c += dc, r += dr) {
        const o = this.at(c, r);
        if (!o) return { col: c, row: r, label: `${word} ${prev.name}` };
        prev = o;
      }
    }
    return null;
  }

  findLinks(): Link[] {
    const out: Link[] = [];
    for (const m of this.machines) {
      const { right, below } = this.neighbours(m);
      for (const [to, dir] of [
        [right, "h"],
        [below, "v"],
      ] as const) {
        if (to)
          out.push({
            key: `${m.id}${dir}${to.id}`,
            from: m,
            to,
            dir,
            live: m.status !== "offline" && to.status !== "offline",
          });
      }
    }
    return out;
  }

  select(id: string) {
    if (this.machines.some((m) => m.id === id)) this.selectedId = id;
  }

  /** Drop a computer on a cell. A computer already there swaps places with it. */
  move(id: string, col: number, row: number): boolean {
    const m = this.machines.find((x) => x.id === id);
    if (!m || !this.inside(col, row) || (m.col === col && m.row === row)) return false;
    const other = this.at(col, row);
    if (other) {
      other.col = m.col;
      other.row = m.row;
    }
    m.col = col;
    m.row = row;
    return true;
  }

  /** Arrow keys: one cell at a time, only into a free cell. */
  nudge(id: string, dc: number, dr: number): boolean {
    const m = this.machines.find((x) => x.id === id);
    if (!m) return false;
    const c = m.col + dc;
    const r = m.row + dr;
    if (!this.inside(c, r) || this.at(c, r)) return false;
    m.col = c;
    m.row = r;
    return true;
  }

  entry(id: string): Found | undefined {
    return this.found.find((f) => f.machine.id === id);
  }

  /** Put a found computer on the desk, in the suggested cell unless another is given. */
  place(id: string, spot: { col: number; row: number } | null = this.spot): boolean {
    const f = this.entry(id);
    if (
      !f ||
      f.state === "placed" ||
      !spot ||
      !this.inside(spot.col, spot.row) ||
      this.at(spot.col, spot.row)
    )
      return false;
    const label =
      this.spot && this.spot.col === spot.col && this.spot.row === spot.row
        ? this.spot.label
        : `column ${String.fromCharCode(65 + spot.col)}, row ${spot.row + 1}`;
    this.machines.push({
      ...$state.snapshot(f.machine),
      status: "connected",
      col: spot.col,
      row: spot.row,
    });
    f.state = "placed";
    f.label = label;
    this.selectedId = id;
    return true;
  }

  /** Take a just-placed computer back off the desk; its row waits again. */
  undoPlace(id: string): boolean {
    const f = this.entry(id);
    if (!f || f.state !== "placed") return false;
    const i = this.machines.findIndex((m) => m.id === id);
    if (i >= 0) this.machines.splice(i, 1);
    f.state = "new";
    f.label = undefined;
    if (this.selectedId === id && this.me) this.selectedId = this.me.id;
    return true;
  }

  /**
   * mDNS heard a computer that is not on the desk. The demo always hears the same one, pi-zero: it is added to the
   * shelf once, however often it is heard, and the window announces it while it waits there. One the user ignored or
   * already placed is not announced again.
   */
  discover(): boolean {
    let f = this.entry("pi");
    if (!f) {
      this.found.push({
        machine: newcomer("pi", "pi-zero", "Windows 11", "192.168.0.52", "2D:8B:F4:61:0E:C3:97:5A"),
        state: "new",
      });
      f = this.entry("pi")!;
    }
    if (f.state !== "new") return false;
    this.#announce("found", f.machine);
    return true;
  }

  /** A computer on the desk comes back on the network and connects. The window announces it. */
  linkUp(id: string): boolean {
    const m = this.machines.find((x) => x.id === id);
    if (!m || m.status !== "offline") return false;
    m.status = "connected";
    this.#announce("connected", m);
    return true;
  }

  /** A connected computer drops off. Control comes back here if it had it; the window announces the drop. */
  linkDown(id: string): boolean {
    const m = this.machines.find((x) => x.id === id);
    if (!m || m.status !== "connected") return false;
    m.status = "offline";
    if (this.leadId === id) this.leadId = this.meId;
    this.#announce("disconnected", m);
    return true;
  }

  /**
   * A connected computer copied more than Burrow's clipboard limit, so it did not come over and pasting here still
   * gives the last thing that did. The window says so, unless sharing or this notice is switched off.
   */
  clipboardTooBig(id: string): boolean {
    const m = this.machines.find((x) => x.id === id);
    if (!m || m.status !== "connected" || !this.clipboardShared || !this.clipboardTooBigNotice)
      return false;
    this.#announce("clipboardTooBig", m);
    return true;
  }

  #announce(kind: NoticeKind, m: Machine) {
    this.notice = { kind, id: m.id, name: m.name };
  }

  /** Set a found computer aside. It stays in the list, grey, and can be restored. */
  ignore(id: string): boolean {
    const f = this.entry(id);
    if (!f || f.state !== "new") return false;
    f.state = "ignored";
    return true;
  }

  restore(id: string): boolean {
    const f = this.entry(id);
    if (!f || f.state !== "ignored") return false;
    f.state = "new";
    return true;
  }

  remove(id: string = this.selectedId): boolean {
    const i = this.machines.findIndex((m) => m.id === id);
    if (i < 0 || this.machines[i].status === "this") return false;
    const m = $state.snapshot(this.machines[i]);
    this.removed = m;
    this.machines.splice(i, 1);
    if (this.leadId === id) this.leadId = this.meId;
    // Off the desk is still nearby: it goes back to the shelf, ready to be placed again.
    const f = this.entry(id);
    if (f) {
      f.state = "new";
      f.label = undefined;
    } else this.found.push({ machine: m, state: "new" });
    if (this.me) this.selectedId = this.me.id;
    return true;
  }

  undoRemove(): boolean {
    const m = this.removed;
    if (!m || this.at(m.col, m.row)) return false;
    this.machines.push(m);
    this.found = this.found.filter((f) => f.machine.id !== m.id);
    this.selectedId = m.id;
    this.removed = null;
    return true;
  }
}
