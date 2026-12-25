import { expect, it } from "vite-plus/test";
import { Tray } from "./tray.svelte";

it("pauses input and clipboard while keeping the links and remote screens", () => {
  const tray = new Tray();
  const d = tray.desk;
  tray.pointerId = "desk";
  expect(tray.pointer?.name).toBe("desk-pc");
  tray.setSharing(false);
  expect(tray.pointer).toBeUndefined();
  expect(d.links.some((l) => l.live)).toBe(false);
  expect(d.takeControl("desk")).toBe(false);
  expect(d.clipboardTooBig("desk")).toBe(false);
  expect(d.openRemote("surface")).toBe(true);
  d.arrive("home");
  expect(d.sharing).toBe(false);
  tray.setSharing(true);
  expect(d.sharing).toBe(true);
  d.arrive("guest");
  tray.setSharing(true);
  expect([d.sharing, d.linked]).toEqual([false, 2]);
});

it("explains failure without requesting a window and distinguishes input access from service loss", () => {
  const tray = new Tray();
  for (const issue of ["permission", "service", "version"] as const) {
    tray.report(issue);
    expect(tray.tip).toContain(tray.issue![0]);
    expect(tray.canShare).toBe(false);
    expect(tray.desk.remoteId).toBeNull();
    expect(tray.desk.isLinked("surface")).toBe(issue === "permission");
  }
});

it("has no pairs on first run and a free cell for every computer in the large sample", () => {
  const tray = new Tray();
  tray.sample("first");
  expect([tray.desk.paired, tray.desk.outside]).toEqual([0, true]);
  tray.sample("many");
  expect(tray.desk.elsewhere.length).toBeGreaterThan(10);
  tray.desk.arrive("home");
  expect(new Set(tray.desk.machines.map((m) => [m.col, m.row].join())).size).toBe(
    tray.desk.machines.length,
  );
});
