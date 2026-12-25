import { describe, expect, it } from "vite-plus/test";
import { Desk, codeFor, PAIRING_TRIES } from "./desk.svelte";

describe("Desk", () => {
  it("suggests the first free cell past the chain to the right", () => {
    const d = new Desk();
    expect(d.spot).toEqual({ col: 4, row: 1, label: "right of desk-pc" });
  });

  it("places a found computer, remembers where, and can take it back", () => {
    const d = new Desk();
    expect(d.place("air")).toBe(true);
    expect(d.at(4, 1)?.id).toBe("air");
    expect(d.entry("air")).toMatchObject({ state: "placed", label: "right of desk-pc" });
    expect(d.selectedId).toBe("air");
    expect(d.place("air")).toBe(false);

    expect(d.undoPlace("air")).toBe(true);
    expect(d.at(4, 1)).toBeUndefined();
    expect(d.entry("air")?.state).toBe("new");
  });

  it("refuses to place on a taken cell or outside the grid", () => {
    const d = new Desk();
    expect(d.place("air", { col: 3, row: 1 })).toBe(false);
    expect(d.place("air", { col: 5, row: 0 })).toBe(false);
    expect(d.entry("air")?.state).toBe("new");
  });

  it("names a chosen cell that is not the suggestion by its coordinates", () => {
    const d = new Desk();
    d.place("air", { col: 0, row: 0 });
    expect(d.entry("air")?.label).toBe("column A, row 1");
  });

  it("greys an ignored computer out instead of dropping it, and restores it", () => {
    const d = new Desk();
    const rows = d.found.length;
    expect(d.ignore("air")).toBe(true);
    expect(d.found.length).toBe(rows);
    expect(d.entry("air")?.state).toBe("ignored");
    expect(d.place("air")).toBe(true);
    expect(d.undoPlace("air")).toBe(true);
    expect(d.ignore("air")).toBe(true);
    expect(d.restore("air")).toBe(true);
    expect(d.newcomers.map((f) => f.machine.id)).toEqual(["air", "surface"]);
  });

  it("puts a computer heard nearby on the shelf once and announces it each time", () => {
    const d = new Desk();
    const rows = d.found.length;
    expect(d.notice).toBeNull();
    expect(d.discover()).toBe(true);
    expect(d.entry("pi")).toMatchObject({
      state: "new",
      machine: { name: "pi-zero", os: "Windows 11", addr: "192.168.0.52" },
    });
    expect(d.notice).toEqual({ kind: "found", id: "pi", name: "pi-zero" });
    const first = d.notice;
    expect(d.discover()).toBe(true);
    expect(d.found.length).toBe(rows + 1);
    expect(d.notice).not.toBe(first);
    expect(d.newcomers.map((f) => f.machine.id)).toEqual(["air", "surface", "pi"]);

    d.notice = null;
    expect(d.ignore("pi")).toBe(true);
    expect(d.discover()).toBe(false);
    expect(d.notice).toBeNull();
    expect(d.entry("pi")?.state).toBe("ignored");
  });

  it("announces a computer that connects or drops off, and gives control back when it drops", () => {
    const d = new Desk();
    expect(d.linkUp("thinkpad")).toBe(true);
    expect(d.machines.find((m) => m.id === "thinkpad")?.status).toBe("connected");
    expect(d.notice).toEqual({ kind: "connected", id: "thinkpad", name: "thinkpad" });
    expect(d.links.every((l) => l.live)).toBe(true);
    expect(d.linkUp("thinkpad")).toBe(false);
    expect(d.linkUp("studio")).toBe(false);

    d.takeControl("desk");
    expect(d.linkDown("desk")).toBe(true);
    expect(d.machines.find((m) => m.id === "desk")?.status).toBe("offline");
    expect(d.notice).toEqual({ kind: "disconnected", id: "desk", name: "desk-pc" });
    expect(d.lead?.id).toBe("studio");
    expect(d.linkDown("desk")).toBe(false);
    expect(d.linkDown("studio")).toBe(false);
  });

  it("announces a clipboard too big to share, unless sharing or that notice is off", () => {
    const d = new Desk();
    expect(d.clipboardTooBig("desk")).toBe(true);
    expect(d.notice).toEqual({ kind: "clipboardTooBig", id: "desk", name: "desk-pc" });
    expect(d.clipboardTooBig("thinkpad")).toBe(false);
    expect(d.clipboardTooBig("studio")).toBe(false);

    d.notice = null;
    d.clipboardTooBigNotice = false;
    expect(d.clipboardTooBig("desk")).toBe(false);
    d.clipboardTooBigNotice = true;
    d.clipboardShared = false;
    expect(d.clipboardTooBig("desk")).toBe(false);
    expect(d.notice).toBeNull();
  });

  it("never announces control moving or a change the user made", () => {
    const d = new Desk();
    d.takeControl("desk");
    d.lookFrom("desk");
    d.lookFrom("studio");
    d.takeControl("studio");
    d.running = false;
    d.running = true;
    d.place("air");
    d.undoPlace("air");
    d.ignore("surface");
    d.restore("surface");
    d.remove("desk");
    d.undoRemove();
    expect(d.notice).toBeNull();
  });

  it("swaps two computers when one is dropped on the other", () => {
    const d = new Desk();
    d.place("air", { col: 3, row: 0 });
    expect(d.move("desk", 3, 0)).toBe(true);
    expect(d.at(3, 0)?.id).toBe("desk");
    expect(d.at(3, 1)?.id).toBe("air");
  });

  it("keeps this computer in the middle: it does not move, and nothing is dropped on it", () => {
    const d = new Desk();
    expect(d.me).toMatchObject({ col: 2, row: 1 });
    expect(d.move("studio", 0, 0)).toBe(false);
    expect(d.nudge("studio", 0, -1)).toBe(false);
    expect(d.move("desk", 2, 1)).toBe(false);
    expect(d.at(2, 1)?.id).toBe("studio");
  });

  it("leaves a computer arranged on the other side where that side puts it", () => {
    const d = new Desk();
    const thinkpad = d.machines.find((m) => m.id === "thinkpad")!;
    expect(d.movable(thinkpad)).toBe(false);
    expect(d.move("thinkpad", 0, 0)).toBe(false);
    expect(d.nudge("thinkpad", 0, -1)).toBe(false);
    expect(d.move("desk", 1, 1)).toBe(false);
    expect(d.at(1, 1)?.id).toBe("thinkpad");
  });

  it("asks a placed computer to pair: it waits with a code until its user types it there", () => {
    const d = new Desk();
    d.place("air");
    const air = d.machines.find((m) => m.id === "air")!;
    expect(air).toMatchObject({ status: "waiting", code: codeFor(air.fp) });
    expect(air.code).toMatch(/^\d{6}$/);
    expect(d.links.find((l) => l.to.id === "air" || l.from.id === "air")?.live).toBe(false);

    expect(d.accepted("air")).toBe(true);
    expect(air).toMatchObject({ status: "connected", code: undefined });
    expect(d.notice).toEqual({ kind: "connected", id: "air", name: "air-13" });
  });

  it("sends a computer that declined back to the shelf and says so in a toast, not a notice", () => {
    const d = new Desk();
    d.place("air");
    expect(d.declinedBy("air")).toBe(true);
    expect(d.machines.some((m) => m.id === "air")).toBe(false);
    expect(d.entry("air")?.state).toBe("new");
    expect(d.declined).toEqual({ name: "air-13" });
    expect(d.notice).toBeNull();
    expect(d.declinedBy("desk")).toBe(false);
  });

  it("places a computer that asks, once the right code is typed, in the mirrored cell and arranged by it", () => {
    const d = new Desk();
    expect(d.askPairing()).toBe(true);
    expect(d.pairing).toMatchObject({ name: "pi-zero", wrong: 0 });
    expect(d.enterCode("000000")).toBe(d.pairingCode() === "000000" ? "paired" : "wrong");
    expect(d.pairing?.wrong).toBe(1);

    expect(d.enterCode(d.pairingCode())).toBe("paired");
    expect(d.pairing).toBeNull();
    // It has studio-mac above it, so studio-mac has it below.
    expect(d.at(2, 2)).toMatchObject({ id: "pi", status: "connected", arrangedOn: "pi" });
    expect(d.notice).toBeNull();
  });

  it("ends a pairing ask after three wrong codes, or when the user declines", () => {
    const d = new Desk();
    d.askPairing();
    const wrong = d.pairingCode() === "111111" ? "222222" : "111111";
    for (let i = 1; i < PAIRING_TRIES; i++) expect(d.enterCode(wrong)).toBe("wrong");
    expect(d.enterCode(wrong)).toBe("declined");
    expect(d.pairing).toBeNull();
    expect(d.machines.some((m) => m.id === "pi")).toBe(false);

    d.askPairing();
    expect(d.declinePairing()).toBe(true);
    expect(d.pairing).toBeNull();
  });

  it("takes the free cell nearest the mirrored one when that is taken", () => {
    const d = new Desk();
    // (3, 1) is desk-pc's: (3, 0), (4, 1) and (3, 2) are one step away and two from the middle.
    expect(d.nearestFree(3, 1)).toEqual({ col: 3, row: 0 });
    expect(d.nearestFree(0, 0)).toEqual({ col: 0, row: 0 });
  });

  it("takes a computer off when it ends the pairing there, and says so", () => {
    const d = new Desk();
    expect(d.pairingEnded("thinkpad")).toBe(true);
    expect(d.at(1, 1)).toBeUndefined();
    expect(d.entry("thinkpad")?.state).toBe("new");
    expect(d.notice).toEqual({ kind: "pairingEnded", id: "thinkpad", name: "thinkpad" });
    expect(d.pairingEnded("studio")).toBe(false);
  });

  it("ends the pairing with a computer arranged there by taking it off here", () => {
    const d = new Desk();
    expect(d.remove("thinkpad")).toBe(true);
    expect(d.entry("thinkpad")?.state).toBe("new");
    expect(d.notice).toBeNull();
  });

  it("nudges only into free cells inside the grid", () => {
    const d = new Desk();
    expect(d.nudge("desk", -1, 0)).toBe(false);
    expect(d.nudge("desk", 0, -1)).toBe(true);
    expect(d.at(3, 0)?.id).toBe("desk");
    expect(d.nudge("desk", 0, -1)).toBe(false);
  });

  it("keeps this computer and puts a removed one back in place", () => {
    const d = new Desk();
    expect(d.remove("studio")).toBe(false);
    expect(d.remove("desk")).toBe(true);
    expect(d.at(3, 1)).toBeUndefined();
    expect(d.selectedId).toBe("studio");
    expect(d.entry("desk")?.state).toBe("new");
    expect(d.undoRemove()).toBe(true);
    expect(d.entry("desk")).toBeUndefined();
    expect(d.at(3, 1)?.id).toBe("desk");
  });

  it("marks joins to an offline computer as not live", () => {
    const d = new Desk();
    const byKey = Object.fromEntries(d.links.map((l) => [l.key, l.live]));
    expect(byKey).toEqual({ thinkpadhstudio: false, studiohdesk: true });
  });

  it("listens on the first free port of the ten, or on the one typed in", () => {
    const d = new Desk();
    expect(d.port).toBe(24801);
    d.portsTaken = [24800, 24801, 24802];
    expect(d.port).toBe(24803);
    d.portAuto = false;
    d.manualPort = 4000;
    expect(d.port).toBe(4000);
  });

  it("reads the computer and tab from a view name", () => {
    expect(Desk.fromView("desk-log")).toMatchObject({ meId: "desk", tab: "log" });
    expect(Desk.fromView("settings")).toMatchObject({ meId: "studio", tab: "settings" });
    expect(Desk.fromView("")).toMatchObject({ meId: "studio", tab: "layout" });
  });

  it("shows the computers from another one, with that one in the middle and the others beside it", () => {
    const d = new Desk();
    expect(d.lookFrom("desk")).toBe(true);
    expect(d.machines.map((m) => [m.id, m.col, m.row])).toEqual([
      ["studio", 1, 1],
      ["desk", 2, 1],
      ["thinkpad", 0, 1],
    ]);
    expect(d.me?.id).toBe("desk");
    expect(d.machines.find((m) => m.id === "studio")).toMatchObject({
      status: "connected",
      // studio-mac placed desk-pc, so desk-pc shows it where studio-mac says.
      arrangedOn: "studio",
    });
    expect(d.lookFrom("thinkpad")).toBe(false);
  });

  it("gives control to whichever computer is used, and takes it back when that one leaves", () => {
    const d = new Desk();
    expect(d.lead?.id).toBe("studio");
    expect(d.takeControl("desk")).toBe(true);
    expect(d.lead?.id).toBe("desk");
    expect(d.takeControl("thinkpad")).toBe(false);
    d.remove("desk");
    expect(d.lead?.id).toBe("studio");
  });
});

describe("Places", () => {
  const at = (scene: string) => Desk.fromScene(scene);
  const cells = (d: Desk) => Object.fromEntries(d.machines.map((m) => [m.id, [m.col, m.row]]));
  const reach = (d: Desk) => Object.fromEntries(d.elsewhere.map((f) => [f.machine.id, f.reach]));

  it("without places is the desk the app has today: nothing elsewhere, and links are what is shared", () => {
    for (const d of [new Desk(), at("app")]) {
      expect([d.hasPlaces, d.places]).toEqual([false, []]);
      expect(d.elsewhere).toEqual([]);
      expect(d.outside).toBe(false);
      expect([d.linked, d.paired]).toEqual([d.live, d.peers]);
    }
  });

  it("opens at a place, and an unknown scene is the office", () => {
    expect(at("").here?.name).toBe("Office");
    expect(at("nowhere").here?.name).toBe("Office");
    expect(at("home").here?.name).toBe("Home");
    expect(at("outside").outside).toBe(true);
  });

  it("keeps the view the address names on top of the scene", () => {
    const d = Desk.fromScene("office", "desk-settings");
    expect([d.meId, d.tab]).toEqual(["desk", "settings"]);
  });

  it("gives every place a desk of its own, with this computer in the middle of each", () => {
    const office = at("office");
    const home = at("home");
    expect(cells(office)).toEqual({ studio: [2, 1], desk: [3, 1], thinkpad: [1, 1] });
    // thinkpad is a laptop: it stands on both, in a cell of its own on each.
    expect(cells(home)).toEqual({
      studio: [2, 1],
      surface: [1, 1],
      kiosk: [2, 0],
      thinkpad: [0, 1],
    });
  });

  it("keeps an arrangement while this computer is away", () => {
    const d = at("office");
    d.move("desk", 2, 2);
    d.arrive("home");
    expect(d.at(2, 2)).toBeUndefined();
    d.arrive("office");
    expect(d.at(2, 2)?.id).toBe("desk");
    expect(d.at(2, 2)?.status).toBe("connected");
  });

  it("shares nothing and links nothing while the network is not known yet", () => {
    const d = at("office");
    d.takeControl("desk");
    d.leave();
    expect([d.between, d.live, d.linked, d.leadId]).toEqual([true, 0, 0, "studio"]);
    expect(reach(d)).toEqual({ surface: "none", kiosk: "none" });
    d.arrive("home");
    expect([d.between, d.live, d.linked]).toEqual([false, 1, 2]);
  });

  it("ends a pairing that was still waiting when the network goes", () => {
    const d = at("office");
    d.place("air");
    d.arrive("home");
    d.arrive("office");
    expect(d.machines.some((m) => m.id === "air")).toBe(false);
    expect(d.entry("air")?.state).toBe("new");
  });

  it("lists a paired computer once, on the desk or elsewhere", () => {
    for (const scene of ["office", "home", "outside"]) {
      const d = at(scene);
      const ids = [...d.machines, ...d.elsewhere.map((f) => f.machine)].map((m) => m.id).sort();
      expect(ids).toEqual(["desk", "kiosk", "studio", "surface", "thinkpad"]);
      expect(d.paired).toBe(4);
    }
  });

  it("is alone outside, where only the links go on", () => {
    const d = at("outside");
    expect(d.machines.map((m) => m.id)).toEqual(["studio"]);
    expect([d.live, d.peers, d.linked, d.found.length]).toEqual([0, 0, 2, 0]);
    expect(d.worst).toBeNull();
    expect(d.latency("surface")).toBeGreaterThan(0);
    expect(d.far(d.selectedId)?.reach).toBe("linked");
  });

  it("tells a computer that does not answer from one there is no way to", () => {
    expect(reach(at("office"))).toEqual({ surface: "linked", kiosk: "silent" });
    expect(reach(at("tailscale-off"))).toEqual({ surface: "none", kiosk: "none" });
    expect(reach(at("tailscale-none"))).toEqual({ surface: "none", kiosk: "none" });
  });

  it("goes on sharing at a place without Tailscale", () => {
    const [on, off] = [at("office"), at("tailscale-off")];
    expect([off.live, off.peers, off.links]).toEqual([on.live, on.peers, on.links]);
    expect(off.remote("desk")).toBe("on");
    expect(off.remote("surface")).toBe("unknown");
  });

  it("opens Remote Desktop to a linked Windows computer, here or elsewhere, and to nothing else", () => {
    const d = at("office");
    expect(d.openRemote("desk")).toBe(true);
    expect(d.openRemote("surface")).toBe(true);
    expect(d.remoteId).toBe("surface");
    for (const id of ["thinkpad", "kiosk", "studio", "air"]) expect(d.openRemote(id)).toBe(false);
    d.running = false;
    expect(d.remote("desk")).toBe("unknown");
    // A Mac is linked like any other; it only takes no Remote Desktop.
    const mac = Desk.fromScene("home");
    mac.places[0].machines[1].os = "macOS 27";
    expect([mac.isLinked("desk"), mac.remote("desk")]).toEqual([true, "never"]);
  });

  it("turns Remote Desktop on where it is off, and only then opens it", () => {
    const d = at("remote-off");
    expect([d.outside, d.selectedId, d.remote("surface"), d.remote("desk")]).toEqual([
      true,
      "surface",
      "off",
      "on",
    ]);
    expect(d.openRemote("surface")).toBe(false);
    expect(d.turnOnRemote("desk")).toBe(false);
    expect(d.turnOnRemote("surface")).toBe(true);
    expect(d.remote("surface")).toBe("turningOn");
    expect([d.turnOnRemote("surface"), d.openRemote("surface")]).toEqual([false, false]);
    expect(d.remoteTurnedOn()?.id).toBe("surface");
    expect(d.remoteTurnedOn()).toBeUndefined();
    expect(d.openRemote("surface")).toBe(true);
    // It is the same computer wherever this one is.
    const home = at("remote-off");
    home.arrive("home");
    expect([home.at(1, 1)?.id, home.remote("surface")]).toEqual(["surface", "off"]);
  });

  it("offers nothing for a computer that does not answer, that a policy holds off or that has Windows Home", () => {
    const d = at("office");
    for (const id of ["kiosk", "thinkpad"]) {
      expect(d.remote(id)).toBe("unknown");
      expect([d.turnOnRemote(id), d.openRemote(id)]).toEqual([false, false]);
    }
    for (const status of ["heldOff", "noHost"] as const) {
      d.remoteSays("surface", status);
      expect(d.remote("surface")).toBe(status);
      expect([d.turnOnRemote("surface"), d.openRemote("surface")]).toEqual([false, false]);
    }
  });

  it("does not take Remote Desktop for on when the link went while it was being turned on", () => {
    const d = at("remote-off");
    d.turnOnRemote("surface");
    d.tailscale = "off";
    expect(d.remoteTurnedOn()).toBeUndefined();
    d.tailscale = "on";
    expect(d.remote("surface")).toBe("off");
  });

  it("keeps the cell of a computer that was taken along, and lists it elsewhere while it is linked", () => {
    const d = at("office");
    expect(d.takeAway("studio")).toBe(false);
    expect(d.takeAway("thinkpad")).toBe(true);
    expect(d.takeAway("thinkpad")).toBe(false);
    expect(d.at(1, 1)).toMatchObject({ id: "thinkpad", status: "offline" });
    expect(d.far("thinkpad")).toMatchObject({ reach: "linked", place: { name: "Home" } });
    expect(d.latency("thinkpad")).toBeGreaterThan(0);
    // One computer, counted once; sharing is still with those that are here.
    expect([d.linked, d.paired, d.live, d.peers]).toEqual([3, 4, 1, 2]);
    // It stands on this desk only: listed without a place.
    d.takeAway("desk");
    expect([d.far("desk")?.reach, d.far("desk")?.place]).toEqual(["linked", undefined]);
    // Without a way there its cell says it all.
    d.tailscale = "off";
    expect([d.far("thinkpad"), d.far("desk")]).toEqual([undefined, undefined]);
    d.tailscale = "on";
    expect(d.linkUp("thinkpad")).toBe(true);
    expect([d.at(1, 1)?.status, d.far("thinkpad")]).toEqual(["connected", undefined]);
  });

  it("makes a place only outside, with a name of its own, and starts it with this computer alone", () => {
    expect(at("office").makePlace("Studio")).toBe(false);
    const d = at("outside");
    for (const name of ["", "  ", "office", " HOME "]) expect(d.makePlace(name)).toBe(false);
    expect(d.makePlace(" Studio ")).toBe(true);
    expect(d.here?.name).toBe("Studio");
    expect(cells(d)).toEqual({ studio: [2, 1] });
    expect(d.elsewhere.length).toBe(4);
    d.arrive("office");
    d.arrive("guest");
    expect(d.here?.name).toBe("Studio");
  });

  it("gives a place one more network, and opens its desk there", () => {
    expect(at("office").joinPlace("home")).toBe(false);
    const d = at("outside");
    expect(d.joinPlace("nowhere")).toBe(false);
    expect(d.joinPlace("home")).toBe(true);
    expect([d.here?.name, d.here?.networks.length, d.places.length]).toEqual(["Home", 2, 2]);
    expect(cells(d)).toEqual(cells(at("home")));
  });

  it("forgets a place and keeps its pairings, listed without a place", () => {
    const d = at("office");
    expect(d.forgetPlace("nowhere")).toBe(false);
    expect(d.onlyAt("home").map((m) => m.id)).toEqual(["surface", "kiosk"]);
    expect(d.forgetPlace("home")).toBe(true);
    expect([d.here?.name, d.places.length, d.paired]).toEqual(["Office", 1, 4]);
    expect(d.elsewhere.map((f) => [f.machine.id, f.place, f.reach])).toEqual([
      ["surface", undefined, "linked"],
      ["kiosk", undefined, "silent"],
    ]);
    expect(d.placesOf("surface")).toEqual([]);
    expect(d.openRemote("surface")).toBe(true);
    expect(d.removeFar("surface")).toBe(true);
    expect(d.far("surface")).toBeUndefined();
  });

  it("is outside at once when the place it is at is forgotten, even the last one", () => {
    const d = at("office");
    d.forgetPlace("office");
    expect([d.outside, d.live, d.placeId]).toEqual([true, 0, null]);
    expect(d.far("desk")).toMatchObject({ reach: "linked" });
    expect(d.far("desk")?.place).toBeUndefined();
    expect(d.far("thinkpad")?.place?.name).toBe("Home");
    d.forgetPlace("home");
    expect([d.outside, d.hasPlaces, d.places.length, d.elsewhere.length]).toEqual([
      true,
      true,
      0,
      4,
    ]);
    expect(d.makePlace("Studio")).toBe(true);
    expect(d.here?.name).toBe("Studio");
  });

  it("keeps this computer in the middle when correcting a match from the other sample view", () => {
    const d = Desk.fromScene("office", "desk-settings");
    d.forgetNetwork();
    expect(d.joinPlace("home")).toBe(true);
    expect(d.at(2, 1)?.id).toBe("desk");
    expect(d.me?.id).toBe("desk");
    expect(d.forgetNetwork()).toBe(true);
  });

  it("remembers both networks, forgets only this one and reuses a desk on return", () => {
    const d = at("outside");
    expect(d.joinPlace("home")).toBe(true);
    expect(d.joinPlace("office")).toBe(false);
    expect(d.here?.networks).toEqual(["home", "guest"]);
    d.move("surface", 2, 2);
    d.arrive("home");
    expect(d.at(2, 2)?.id).toBe("surface");
    expect(d.forgetNetwork()).toBe(true);
    expect([d.outside, d.live]).toEqual([true, 0]);
    d.arrive("guest");
    expect(d.here?.name).toBe("Home");
    d.arrive("home");
    expect(d.outside).toBe(true);
    expect(d.joinPlace("office")).toBe(true);
    expect(d.here?.name).toBe("Office");
  });

  it("keeps marks through renames and rejects stale network choices and duplicate marks", () => {
    const d = at("outside");
    d.leave();
    expect(d.joinPlace("home")).toBe(false);
    expect(d.makePlace("Studio")).toBe(false);
    d.arrive("new");
    expect(d.makePlace("Studio", "Steps")).toBe(false);
    expect(d.makePlace("Studio", "Kite")).toBe(true);
    d.renamePlace(d.here!.id, "Field");
    expect(d.here?.mark).toBe("Kite");
    expect(d.renamePlace(d.here!.id, "Taken", "Ears")).toBe(false);
    expect(d.here?.name).toBe("Field");
    expect(d.renamePlace(d.here!.id, "Field", "Clover")).toBe(true);
    expect(d.here?.mark).toBe("Clover");
    for (let i = 0; i < 12; i++) {
      d.arrive(`network-${i}`);
      expect(d.makePlace(`Desk ${i}`)).toBe(true);
    }
    expect(new Set(d.places.map((p) => p.mark)).size).toBe(15);
  });

  it("renames a place, but not to nothing or to another's name", () => {
    const d = at("office");
    expect(d.renamePlace("home", " ")).toBe(false);
    expect(d.renamePlace("home", "Office")).toBe(false);
    expect(d.renamePlace("home", "home")).toBe(true);
    expect(d.renamePlace("home", "Flat")).toBe(true);
    expect(d.elsewhere[0].place?.name).toBe("Flat");
  });

  it("ends the pairing with a computer elsewhere on its place's desk too", () => {
    const d = at("office");
    d.openRemote("surface");
    expect(d.removeFar("surface")).toBe(true);
    expect(d.removeFar("desk")).toBe(false);
    expect([d.remoteId, d.far("surface"), d.selectedId]).toEqual([null, undefined, "studio"]);
    d.arrive("home");
    expect(d.at(1, 1)).toBeUndefined();
  });

  it("ends the pairing with a computer of two desks on both", () => {
    const d = at("office");
    expect(d.placesOf("thinkpad").map((p) => p.name)).toEqual(["Office", "Home"]);
    d.remove("thinkpad");
    expect(d.placesOf("thinkpad")).toEqual([]);
    d.arrive("home");
    expect(d.at(0, 1)).toBeUndefined();
  });
});
