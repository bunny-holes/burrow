import { describe, expect, it } from "vite-plus/test";
import { Desk } from "./desk.svelte";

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
    expect(d.move("desk", 1, 1)).toBe(true);
    expect(d.at(1, 1)?.id).toBe("desk");
    expect(d.at(3, 1)?.id).toBe("thinkpad");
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

  it("shows the same layout from another computer, with only this computer moving", () => {
    const d = new Desk();
    const before = d.machines.map((m) => [m.id, m.col, m.row]);
    expect(d.lookFrom("desk")).toBe(true);
    expect(d.machines.map((m) => [m.id, m.col, m.row])).toEqual(before);
    expect(d.me?.id).toBe("desk");
    expect(d.machines.find((m) => m.id === "studio")?.status).toBe("connected");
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
