import { nextMark, type Mark } from "./placeMarks";

export type Tab = "layout" | "settings" | "log";
/** `waiting`: placed here, and its user has not typed the code this computer shows yet. */
export type Status = "this" | "connected" | "waiting" | "offline";

export interface Machine {
  id: string;
  name: string;
  os: string;
  addr: string;
  fp: string;
  status: Status;
  col: number;
  row: number;
  /**
   * The computer whose user placed the other and so arranges the two. Undefined for this computer and for a computer
   * placed here: only the one that arranges moves the pair; the other shows it mirrored and can only end the pairing.
   */
  arrangedOn?: string;
  /** While waiting: the code its user types there. Never sent: both ends work it out from the connection. */
  code?: string;
  /** Its Tailscale address, told over the link when the two were together: where it is dialed when it is not nearby. */
  tail?: string;
}

/**
 * Somewhere this computer is used: the network it is on, with the name a person gave it. The router tells one network
 * from another, since a Wi-Fi's name can't be read without a permission. Each place keeps its own desk and shelf.
 */
export interface Place {
  id: string;
  name: string;
  mark: Mark;
  /** Several routers can open this desk, for example a cable and Wi-Fi. */
  networks: string[];
  /** One computer can stand on the desks of several places, as a laptop does. */
  machines: Machine[];
  found: Found[];
}

/** The Tailscale already on this computer. Burrow contains none, and only says how it is. */
export type Tailscale = "on" | "off" | "none";

/**
 * How a computer at another place stands: linked over Tailscale; silent, when there is a way but it does not answer; or
 * no way there, because this computer's Tailscale (or its network, or Burrow) is off.
 */
export type Reach = "linked" | "silent" | "none";

/**
 * A paired computer that is not at this place. One that has a cell on this desk keeps it, drawn as offline, and is here
 * as well while it is linked from somewhere else.
 */
export interface Far {
  machine: Machine;
  /** The place it is listed under, or undefined when it stands on no other desk, as after its place was forgotten. */
  place?: Place;
  reach: Reach;
}

/**
 * Remote Desktop to a Windows computer, as the Burrow on it says: on; off; held off there by a policy; or not to be had,
 * with Windows Home.
 */
export type RemoteStatus = "on" | "off" | "heldOff" | "noHost";
/** The same, with what this computer knows: it is being turned on from here, or the two are not linked. */
export type RemoteState = RemoteStatus | "turningOn" | "unknown" | "never";

/** The states the draft shows for places. */
export type Scene =
  | "office"
  | "home"
  | "outside"
  | "tailscale-off"
  | "tailscale-none"
  | "remote-off";
export const SCENES: Scene[] = [
  "office",
  "home",
  "outside",
  "tailscale-off",
  "tailscale-none",
  "remote-off",
];

/** A computer that placed this one asks to be placed too; its user types the code it shows. */
export interface PairingAsk {
  id: string;
  name: string;
  os: string;
  /** Where it has this computer on its desk: it goes in the mirrored cell here. */
  col: number;
  row: number;
  /** Wrong codes typed so far; the third ends the ask. */
  wrong: number;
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
 * The only news the window announces: a computer found nearby, connected, disconnected, a clipboard too big to share
 * (so pasting here does nothing new), or a pairing ended on the other computer. Control moving and the user's own
 * changes are never announced. A computer asking to pair is the pairing dialog, not a notice.
 */
export type NoticeKind =
  | "found"
  | "connected"
  | "disconnected"
  | "clipboardTooBig"
  | "pairingEnded";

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
/** This computer's cell: every desk is drawn around the computer it runs on. */
export const MIDDLE = { col: 2, row: 1 } as const;
/** Wrong codes a pairing allows before it ends as declined. */
export const PAIRING_TRIES = 3;
export const TABS: Tab[] = ["layout", "settings", "log"];

/**
 * The ports Burrow uses when the port is automatic: the usual 24800 and the nine above it. Every Burrow listens on
 * the first one that is free; one given only a host name tries them in the same order, one up at a time, so the two
 * meet without anyone typing a port. Over mDNS the port also travels in the service record.
 */
export const PORTS = Array.from({ length: 10 }, (_, i) => 24800 + i);
/** A believable LAN: mostly 2–3 ms with the odd spike. */
const PING = [2, 2, 3, 2, 4, 2, 3, 2, 2, 6, 3, 2];
/** The same over Tailscale, from one place to another. */
const FAR_PING = [18, 18, 19, 18, 21, 18, 20, 18, 19, 26, 19, 18];

function sampleMachines(): Machine[] {
  return [
    {
      id: "studio",
      name: "studio-mac",
      os: "macOS 27",
      addr: "192.168.0.12",
      tail: "100.64.0.12",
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
      tail: "100.64.0.21",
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
      tail: "100.64.0.34",
      status: "offline",
      col: 1,
      row: 1,
      fp: "5E:B2:47:C9:11:08:FA:63",
      // Its user placed studio-mac, so it arranges the two: here it is shown where it says, and stays there.
      arrangedOn: "thinkpad",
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
 * The two places of the sample. At the office the computers of the first draft stand beside this one; at home others
 * do, in other cells, so the two desks are told apart at a glance. thinkpad is a laptop: it stands on both.
 */
function samplePlaces(): Place[] {
  const [air, surface, kiosk] = sampleFound().map((f) => f.machine);
  const [me, , thinkpad] = sampleMachines();
  return [
    {
      id: "office",
      name: "Office",
      mark: "Steps",
      networks: ["office"],
      machines: sampleMachines(),
      found: [{ machine: air, state: "new" }],
    },
    {
      id: "home",
      name: "Home",
      mark: "Ears",
      networks: ["home"],
      machines: [
        { ...me, addr: "192.168.1.12" },
        { ...surface, addr: "192.168.1.47", tail: "100.64.0.47", col: 1, row: 1 },
        { ...kiosk, addr: "192.168.1.61", tail: "100.64.0.61", col: 2, row: 0 },
        { ...thinkpad, addr: "192.168.1.34", col: 0, row: 1 },
      ],
      found: [],
    },
  ];
}
/** The sample's computers that do not answer. */
const SILENT = ["thinkpad", "kiosk"];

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
  /** Pausing local sharing leaves links and Remote Desktop available. */
  sharingEnabled = $state(true);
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
  /** A computer asking to pair, or null. The dialog shows it; one at a time. */
  pairing = $state<PairingAsk | null>(null);
  /**
   * News from outside that the window is announcing, or null: a computer found nearby, connected, disconnected, or
   * a clipboard too big to share.
   * A new object each time, so the same news again starts the notice over. The window clears it when the notice goes.
   * The cursor crossing to another computer happens all the time, so control moving is never news.
   */
  notice = $state<Notice | null>(null);

  /**
   * Whether this desk knows places. Without them it is the desk the app has today, one for every network, which is what
   * the site draws; the draft opens with them.
   */
  network = $state<string | null>(null);
  hasPlaces = $derived(this.network !== null);
  /** The places a person has named. */
  places = $state<Place[]>([]);
  suggestedMark = $derived(nextMark(this.places.map((p) => p.mark)));
  /** Paired computers that stand on no desk any more, because their place was forgotten. */
  unplaced = $state<Machine[]>([]);
  /** Where this computer is, or null on a network that is not a place: there it is alone, and nothing is shared. */
  placeId = $state<string | null>(null);
  /** The network just changed, and which one it is now is not known yet. Nothing is linked for that moment. */
  between = $state(false);
  tailscale = $state<Tailscale>("on");
  /** Computers that do not answer, wherever they are. */
  silent = $state<string[]>([]);
  /** Computers of this desk that are somewhere else now, on and linked over Tailscale: a laptop that was taken along. */
  away = $state<string[]>([]);
  /** Remote Desktop as each Windows computer says it is; on where nothing is said. */
  remotes = $state<Record<string, RemoteStatus>>({});
  /** The computer that was asked to turn on its Remote Desktop, until it says that it did. */
  turningOnId = $state<string | null>(null);
  /** The computer whose screen is open in the Remote Desktop window. */
  remoteId = $state<string | null>(null);
  /** Whether that window has said how to get the keyboard back. It says so once, the first time it opens. */
  remoteTold = $state(false);

  me = $derived(this.machines.find((m) => m.status === "this"));
  lead = $derived(this.machines.find((m) => m.id === this.leadId));
  /** The place this computer is at. */
  here = $derived(this.places.find((p) => p.id === this.placeId));
  /** On a network that is not a place. */
  outside = $derived(this.hasPlaces && !this.here);
  sharing = $derived(
    this.running && this.sharingEnabled && this.inputAllowed && !this.outside && !this.between,
  );
  /** Paired computers that are not at this place, in the order of their places. */
  elsewhere = $derived.by(() => this.findElsewhere());
  selected = $derived(
    this.machines.find((m) => m.id === this.selectedId) ?? this.far(this.selectedId)?.machine,
  );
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
    for (const { machine, reach } of this.elsewhere) {
      if (reach !== "linked") continue;
      const s = (this.samples[machine.id] ??= []);
      s.push(FAR_PING[(this.#tick + machine.id.length) % FAR_PING.length]);
      if (s.length > 40) s.shift();
    }
  }
  latency(id: string): number | null {
    const s = this.samples[id];
    return this.running && s?.length ? s[s.length - 1] : null;
  }
  /** The slowest link that carries this keyboard and mouse, which is the one you feel. */
  worst = $derived.by(() => {
    const all = this.machines
      .filter((m) => m.status === "connected")
      .map((m) => this.latency(m.id));
    const got = all.filter((v): v is number => v !== null);
    return got.length ? Math.max(...got) : null;
  });
  live = $derived(this.machines.filter((m) => m.status === "connected").length);
  /** A computer placed here is told why it went back: the answer to what the user did, so a toast. */
  declined = $state<{ name: string } | null>(null);
  peers = $derived(this.machines.filter((m) => m.status !== "this").length);
  /** Links count wherever the other computer is; sharing (`live` of `peers`) is only with those on this desk. */
  linked = $derived(this.live + this.elsewhere.filter((f) => f.reach === "linked").length);
  paired = $derived(this.peers + this.elsewhere.filter((f) => !this.onDesk(f.machine.id)).length);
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

  /**
   * The draft as it opens: at a place, or in the scene the address names, as in index.html?scene=outside. The scene
   * "app" is the desk the app has today, without places: what `scripts/ui-compare.mjs` puts beside it until the app has
   * them too.
   */
  static fromScene(scene: string, view = ""): Desk {
    const d = Desk.fromView(view);
    if (scene === "app") return d;
    const me = d.meId;
    d.show(SCENES.find((s) => s === scene) ?? "office");
    d.lookFrom(me);
    return d;
  }

  /** Puts the sample back to the start of a scene. */
  show(scene: Scene) {
    this.meId = this.leadId = "studio";
    this.machines = sampleMachines();
    this.places = samplePlaces();
    this.unplaced = [];
    this.silent = [...SILENT];
    this.away = [];
    this.remotes = scene === "remote-off" ? { surface: "off" } : {};
    this.remoteTold = false;
    this.tailscale = scene === "tailscale-off" ? "off" : scene === "tailscale-none" ? "none" : "on";
    this.turningOnId = this.remoteId = null;
    this.removed = this.pairing = this.notice = this.declined = null;
    const out = scene === "outside" || scene === "remote-off";
    this.#enter(out ? "guest" : scene === "home" ? "home" : "office");
    if (scene === "remote-off") this.selectedId = "surface";
  }

  /** Reads a view name such as "desk-settings" or "log", from the address: index.html?view=desk-settings. */
  static fromView(view: string): Desk {
    const h = view.trim();
    return new Desk({
      me: h.startsWith("desk") ? "desk" : undefined,
      tab: TABS.find((t) => t !== "layout" && h.endsWith(t)) ?? "layout",
    });
  }

  /**
   * The demo's "look from" switch: the same computers, seen on another one. Every desk has the computer it runs on in
   * the middle, so the board shifts by one step until that one is there, and the others keep their places beside it.
   */
  lookFrom(id: string): boolean {
    const next = this.machines.find((m) => m.id === id);
    if (!next || next.status === "offline" || next.id === this.meId) return false;
    const dc = MIDDLE.col - next.col;
    const dr = MIDDLE.row - next.row;
    if (!this.machines.every((m) => this.inside(m.col + dc, m.row + dr))) return false;
    for (const m of this.machines) {
      m.col += dc;
      m.row += dr;
    }
    const prev = this.me;
    if (prev) {
      prev.status = "connected";
      // The pair is arranged where it was: seen from the other side, the one that arranges it is locked.
      prev.arrangedOn = next.arrangedOn === undefined ? prev.id : undefined;
    }
    next.status = "this";
    next.arrangedOn = undefined;
    this.meId = id;
    if (this.selectedId === id && prev) this.selectedId = prev.id;
    return true;
  }

  /** Whether the user may move this computer's card here: not this computer, which stays in the middle, and not one arranged on the other computer. */
  movable(m: Machine): boolean {
    return m.status !== "this" && m.arrangedOn === undefined;
  }

  /** Someone picks up another computer's mouse: control goes there. Only a computer that is on can take it. */
  takeControl(id: string): boolean {
    if (id !== this.meId && !this.sharing) return false;
    const m = this.machines.find((x) => x.id === id);
    if (!m || m.status === "offline" || id === this.leadId) return false;
    this.leadId = id;
    return true;
  }

  // --- Places -------------------------------------------------------------------------------------------------------

  onDesk(id: string): boolean {
    return this.machines.some((m) => m.id === id);
  }

  /** The network went away: until Burrow knows the next one, nothing answers and nothing is shared. */
  leave() {
    this.#keep();
    this.between = true;
    for (const m of this.machines) if (m.status === "connected") m.status = "offline";
    this.leadId = this.meId;
    this.removed = this.turningOnId = null;
  }
  /** Puts this desk and its shelf away with their place. */
  #keep() {
    const p = this.here;
    if (!p) return;
    // A pairing that was still waiting ends with the network; its computer is back on that place's shelf.
    for (const m of this.machines.filter((x) => x.status === "waiting")) this.undoPlace(m.id);
    p.machines = $state.snapshot(this.machines);
    p.found = $state.snapshot(this.found);
  }

  /** Arrival is reported by router, including on return to a second network of a place. */
  arrive(network: string) {
    if (!this.between) this.leave();
    this.#enter(network);
  }

  #enter(network: string) {
    this.network = network;
    const p = this.places.find((x) => x.networks.includes(network));
    const me = $state.snapshot(this.me)!;
    this.between = false;
    this.placeId = p?.id ?? null;
    if (p) {
      // The draft can look from a different computer. Keep that traveller in the
      // centre even when the sample desk was drawn for the original traveller.
      const known = p.machines.some((m) => m.id === this.meId);
      this.machines = $state
        .snapshot(p.machines)
        .map((m) =>
          !known && m.status === "this"
            ? { ...me, ...MIDDLE }
            : { ...m, status: this.#statusOf(m) },
        );
    } else {
      this.machines = [{ ...me, addr: "10.0.0.24", ...MIDDLE }];
    }
    this.found = p ? $state.snapshot(p.found) : [];
    this.samples = {};
    for (let i = 0; i < 40; i++) this.ping();
    this.leadId = this.meId;
    this.selectedId =
      this.machines.find((m) => m.status === "connected")?.id ??
      this.elsewhere.find((f) => f.reach === "linked")?.machine.id ??
      this.meId;
  }
  #statusOf(m: Machine): Status {
    if (m.id === this.meId) return "this";
    return this.silent.includes(m.id) || this.away.includes(m.id) ? "offline" : "connected";
  }

  findElsewhere(): Far[] {
    const out: Far[] = [];
    const way = this.running && !this.between && this.tailscale === "on";
    const add = (machine: Machine, place?: Place) => {
      const id = machine.id;
      if (id === this.meId || out.some((f) => f.machine.id === id)) return;
      const reach = !way ? "none" : this.silent.includes(id) ? "silent" : "linked";
      // A computer of this desk is listed only while it is linked from somewhere else: otherwise its cell says it all.
      if (this.onDesk(id) && !(reach === "linked" && this.away.includes(id))) return;
      out.push({ machine, place, reach });
    };
    for (const place of this.places)
      if (place.id !== this.placeId) for (const m of place.machines) add(m, place);
    for (const m of this.unplaced) add(m);
    if (this.hasPlaces) for (const m of this.machines) add(m);
    return out;
  }
  far(id: string): Far | undefined {
    return this.elsewhere.find((f) => f.machine.id === id);
  }
  /** The other computers on a place's desk. */
  computersAt(p: Place): Machine[] {
    const machines = p.id === this.placeId ? this.machines : p.machines;
    return machines.filter((m) => m.id !== this.meId && m.status !== "waiting");
  }
  /** The places whose desks a computer stands on. */
  placesOf(id: string): Place[] {
    return this.places.filter((p) => this.computersAt(p).some((m) => m.id === id));
  }

  /** A computer of this desk was taken somewhere else and answers from there. Its cell waits for it. */
  takeAway(id: string): boolean {
    const m = this.machines.find((x) => x.id === id);
    if (!m || m.status === "this" || m.status === "waiting" || this.away.includes(id)) return false;
    this.silent = this.silent.filter((x) => x !== id);
    this.away.push(id);
    m.status = "offline";
    if (this.leadId === id) this.leadId = this.meId;
    this.samples[id] = [];
    this.ping();
    return true;
  }

  /** The person says this network is a new place: it gets a desk of its own, with only this computer on it. */
  makePlace(name: string, mark = this.suggestedMark): boolean {
    const n = name.trim();
    if (
      !this.outside ||
      this.between ||
      !this.network ||
      !n ||
      this.placeNamed(n) ||
      this.places.some((p) => p.mark === mark)
    )
      return false;
    const id = `place-${++this.#made}`;
    this.places.push({
      id,
      name: n,
      mark,
      networks: [],
      machines: $state.snapshot(this.machines),
      found: [],
    });
    return this.joinPlace(id);
  }

  joinPlace(id: string): boolean {
    const place = this.places.find((p) => p.id === id);
    if (!place || !this.outside || this.between || !this.network) return false;
    place.networks.push(this.network);
    this.#enter(this.network);
    return true;
  }

  forgetNetwork(): boolean {
    const place = this.here;
    if (!place || this.between || !this.network) return false;
    place.networks = place.networks.filter((n) => n !== this.network);
    this.arrive(this.network);
    return true;
  }

  #made = 0;
  placeNamed(name: string): Place | undefined {
    const n = name.trim().toLowerCase();
    return this.places.find((p) => p.name.toLowerCase() === n);
  }
  renamePlace(id: string, name: string, mark?: Mark): boolean {
    const p = this.places.find((x) => x.id === id);
    const n = name.trim();
    if (!p || !n || (this.placeNamed(n)?.id ?? id) !== id) return false;
    if (mark !== undefined) {
      if (this.places.some((other) => other.id !== id && other.mark === mark)) return false;
      p.mark = mark;
    }
    p.name = n;
    return true;
  }
  /** The computers that would stand on no desk without this place. */
  onlyAt(id: string): Machine[] {
    const p = this.places.find((x) => x.id === id);
    return p ? this.computersAt(p).filter((m) => this.placesOf(m.id).length === 1) : [];
  }
  /**
   * Its desk goes and its networks are not known any more. The pairings stay: a computer that stands on no other desk is
   * listed elsewhere, without a place.
   */
  forgetPlace(id: string): boolean {
    if (this.between || !this.network || !this.places.some((p) => p.id === id)) return false;
    const here = id === this.placeId;
    if (here) this.#keep();
    this.unplaced.push(...$state.snapshot(this.onlyAt(id)));
    this.places = this.places.filter((p) => p.id !== id);
    if (here) this.#enter(this.network);
    return true;
  }

  /** Whether two computers are linked now, nearby or over Tailscale. */
  isLinked(id: string): boolean {
    if (!this.running) return false;
    const near = this.machines.find((x) => x.id === id)?.status === "connected";
    return near || this.far(id)?.reach === "linked";
  }

  /**
   * Remote Desktop to a computer. It needs only a link, so it is the same at this place and from outside. Only Windows
   * takes it, and only the Burrow on that computer knows whether it is on.
   */
  remote(id: string): RemoteState {
    const m = this.machines.find((x) => x.id === id) ?? this.far(id)?.machine;
    if (!m || m.id === this.meId || !m.os.startsWith("Windows")) return "never";
    if (!this.isLinked(id)) return "unknown";
    return this.turningOnId === id ? "turningOn" : (this.remotes[id] ?? "on");
  }
  openRemote(id: string): boolean {
    if (this.remote(id) !== "on") return false;
    this.remoteId = id;
    return true;
  }
  /** Asks the Burrow on that computer to turn it on, after the person said yes. */
  turnOnRemote(id: string): boolean {
    if (this.turningOnId || this.remote(id) !== "off") return false;
    this.turningOnId = id;
    return true;
  }
  /** The computer that was asked says it is on. One that is not linked any more says nothing. */
  remoteTurnedOn(): Machine | undefined {
    const id = this.turningOnId;
    this.turningOnId = null;
    if (!id || !this.isLinked(id)) return undefined;
    this.remoteSays(id, "on");
    return this.machines.find((x) => x.id === id) ?? this.far(id)?.machine;
  }
  /** The Burrow on a computer says how Remote Desktop is there. */
  remoteSays(id: string, status: RemoteStatus) {
    this.remotes[id] = status;
    if (this.turningOnId === id) this.turningOnId = null;
    if (status !== "on" && this.remoteId === id) this.remoteId = null;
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
            // The pointer crosses only between computers that are paired: a waiting one is not trusted yet.
            live:
              this.sharing && [m, to].every((x) => x.status === "this" || x.status === "connected"),
          });
      }
    }
    return out;
  }

  select(id: string) {
    if (this.onDesk(id) || this.far(id)) this.selectedId = id;
  }

  /**
   * Drop a computer on a cell. A computer already there swaps places with it. This computer and the computers arranged
   * on the other side stay where they are, and nothing is dropped on them.
   */
  move(id: string, col: number, row: number): boolean {
    const m = this.machines.find((x) => x.id === id);
    if (!m || !this.movable(m) || !this.inside(col, row) || (m.col === col && m.row === row))
      return false;
    const other = this.at(col, row);
    if (other && !this.movable(other)) return false;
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
    if (!m || !this.movable(m)) return false;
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
    // It is asked to place this computer too, and waits for its user to type the code shown here.
    this.machines.push({
      ...$state.snapshot(f.machine),
      status: "waiting",
      code: codeFor(f.machine.fp),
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
    this.silent = this.silent.filter((x) => x !== id);
    this.away = this.away.filter((x) => x !== id);
    this.#announce("connected", m);
    return true;
  }

  /** A connected computer drops off. Control comes back here if it had it; the window announces the drop. */
  linkDown(id: string): boolean {
    const m = this.machines.find((x) => x.id === id);
    if (!m || m.status !== "connected") return false;
    m.status = "offline";
    if (!this.silent.includes(id)) this.silent.push(id);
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
    if (
      !m ||
      m.status !== "connected" ||
      !this.sharing ||
      !this.clipboardShared ||
      !this.clipboardTooBigNotice
    )
      return false;
    this.#announce("clipboardTooBig", m);
    return true;
  }

  #announce(kind: NoticeKind, m: Machine) {
    this.notice = { kind, id: m.id, name: m.name };
  }

  /** The computer placed here typed the code: the two are paired, and it is told as connected. */
  accepted(id: string): boolean {
    const m = this.machines.find((x) => x.id === id);
    if (!m || m.status !== "waiting") return false;
    m.status = "connected";
    m.code = undefined;
    this.#announce("connected", m);
    return true;
  }

  /** The computer placed here will not place this one: its card goes back to the shelf, and a toast says so. */
  declinedBy(id: string): boolean {
    const m = this.machines.find((x) => x.id === id);
    if (!m || m.status !== "waiting") return false;
    this.machines.splice(this.machines.indexOf(m), 1);
    const f = this.entry(id);
    if (f) {
      f.state = "new";
      f.label = undefined;
    }
    if (this.selectedId === id && this.me) this.selectedId = this.me.id;
    this.declined = { name: m.name };
    return true;
  }

  /**
   * The demo's computer nearby, pi-zero, placed this computer above itself and asks to be placed too. Its user is at
   * the other computer, so the code to type is the one pi-zero shows.
   */
  askPairing(): boolean {
    if (this.pairing || this.machines.some((m) => m.id === "pi")) return false;
    this.pairing = { id: "pi", name: "pi-zero", os: "Windows 11", col: 2, row: 0, wrong: 0 };
    return true;
  }

  /** What the asking computer shows. The demo knows it; the app works it out from the connection. */
  pairingCode(): string {
    return codeFor(PI_FP);
  }

  /**
   * The user typed a code for the computer that asks. The right one places it in the mirror of the cell it has this
   * computer in, or the nearest free cell, arranged by it; a wrong one is counted, and the last one allowed declines.
   */
  enterCode(code: string): "paired" | "wrong" | "declined" | "none" {
    const ask = this.pairing;
    if (!ask) return "none";
    if (code.replace(/\s/g, "") !== this.pairingCode()) {
      ask.wrong++;
      if (ask.wrong < PAIRING_TRIES) return "wrong";
      this.pairing = null;
      return "declined";
    }
    const cell = this.nearestFree(COLS - 1 - ask.col, ROWS - 1 - ask.row);
    this.pairing = null;
    if (!cell) return "declined";
    this.machines.push({
      id: ask.id,
      name: ask.name,
      os: ask.os,
      addr: "192.168.0.52",
      fp: PI_FP,
      status: "connected",
      col: cell.col,
      row: cell.row,
      arrangedOn: ask.id,
    });
    const f = this.entry(ask.id);
    if (f) f.state = "placed";
    this.selectedId = ask.id;
    return "paired";
  }

  /** The user said no to the computer that asks. */
  declinePairing(): boolean {
    if (!this.pairing) return false;
    this.pairing = null;
    return true;
  }

  /** The free cell nearest to the one wanted: fewest steps, then nearest this computer, then reading order. */
  nearestFree(col: number, row: number): { col: number; row: number } | null {
    let best: { col: number; row: number; key: [number, number] } | null = null;
    for (let r = 0; r < ROWS; r++)
      for (let c = 0; c < COLS; c++) {
        if (this.at(c, r)) continue;
        const key: [number, number] = [
          Math.abs(c - col) + Math.abs(r - row),
          Math.abs(c - MIDDLE.col) + Math.abs(r - MIDDLE.row),
        ];
        if (!best || key[0] < best.key[0] || (key[0] === best.key[0] && key[1] < best.key[1]))
          best = { col: c, row: r, key };
      }
    return best && { col: best.col, row: best.row };
  }

  /** The other computer ended the pairing: it comes off this desk too, back to the shelf, and the window says so. */
  pairingEnded(id: string): boolean {
    const m = this.machines.find((x) => x.id === id);
    if (!m || m.status === "this") return false;
    this.machines.splice(this.machines.indexOf(m), 1);
    this.#offEveryDesk(id);
    if (this.leadId === id) this.leadId = this.meId;
    const f = this.entry(id);
    if (f) {
      f.state = "new";
      f.label = undefined;
    } else
      this.found.push({
        machine: { ...$state.snapshot(m), arrangedOn: undefined, code: undefined },
        state: "new",
      });
    if (this.selectedId === id && this.me) this.selectedId = this.me.id;
    this.#announce("pairingEnded", m);
    return true;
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
    // Taking it off ends the pairing on both computers, so placing it again starts with a new code.
    const m = { ...$state.snapshot(this.machines[i]), arrangedOn: undefined, code: undefined };
    this.removed = m;
    this.machines.splice(i, 1);
    this.#offEveryDesk(id);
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

  /**
   * Ends the pairing with a computer at another place. It comes off the desk of every place; pairing again needs the two
   * together, so there is no undo from here.
   */
  removeFar(id: string): boolean {
    if (!this.far(id) || this.onDesk(id)) return false;
    this.#offEveryDesk(id);
    if (this.remoteId === id) this.remoteId = null;
    this.selectedId = this.meId;
    return true;
  }
  #offEveryDesk(id: string) {
    for (const p of this.places) p.machines = p.machines.filter((m) => m.id !== id);
    this.unplaced = this.unplaced.filter((m) => m.id !== id);
    this.away = this.away.filter((x) => x !== id);
  }

  /** Putting a removed computer back places it again: it waits for its user to type a new code. */
  undoRemove(): boolean {
    const m = this.removed;
    if (!m || this.at(m.col, m.row)) return false;
    this.machines.push(
      m.status === "offline" ? m : { ...m, status: "waiting", code: codeFor(m.fp) },
    );
    this.found = this.found.filter((f) => f.machine.id !== m.id);
    this.selectedId = m.id;
    this.removed = null;
    return true;
  }
}

/** pi-zero's fingerprint in the demo, the computer that asks to pair. */
const PI_FP = "2D:8B:F4:61:0E:C3:97:5A";

/**
 * A six-digit code for the demo, made from a fingerprint so the same computer shows the same one. The app makes it
 * from both fingerprints and two random numbers exchanged when the connection stands (`PLAN.md` §1).
 */
export function codeFor(fp: string): string {
  let n = 0;
  for (const ch of fp) n = (n * 31 + ch.charCodeAt(0)) % 1_000_000;
  return String(n).padStart(6, "0");
}

/** A code as people read it: two groups of three. */
export function spaced(code: string): string {
  return `${code.slice(0, 3)} ${code.slice(3)}`;
}
