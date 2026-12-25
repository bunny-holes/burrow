import { page } from "vite-plus/test/browser";
import { beforeEach, expect, it } from "vite-plus/test";
import { render } from "vitest-browser-svelte";
import { tick } from "svelte";
import TrayPage from "./+page.svelte";
import "../layout.css";

const button = (name: string | RegExp) =>
  page.getByRole("button", { name, exact: typeof name === "string" });
const trayIcon = () => button(/^Burrow ·/);
const panel = () => page.getByRole("dialog", { name: "Burrow", exact: true });
const key = (key: string) =>
  document.activeElement!.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }));
async function sample(value: string) {
  const el = page.getByRole("combobox", { name: "Sample" }).element() as HTMLSelectElement;
  el.value = value;
  el.dispatchEvent(new Event("change", { bubbles: true }));
  await tick();
}

beforeEach(async () => {
  await page.viewport(980, 840);
  await render(TrayPage);
});

it("opens once, closes on repeat, Escape and an outside click", async () => {
  await trayIcon().click();
  await expect.element(panel()).toHaveFocus();
  await trayIcon().click();
  await expect.element(panel()).not.toBeInTheDocument();
  await trayIcon().click();
  key("Escape");
  await expect.element(trayIcon()).toHaveFocus();
  await trayIcon().click();
  document
    .querySelector("[data-anchor=desktop]")!
    .dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
  await expect.element(panel()).not.toBeInTheDocument();
});

it("shares one switch with the keyboard menu, keeps Remote Desktop and quits explicitly", async () => {
  await trayIcon().click();
  await page.getByRole("switch", { name: "Sharing" }).click();
  await expect.element(button("Open Remote Desktop to surface-7")).toBeVisible();
  trayIcon()
    .element()
    .dispatchEvent(new MouseEvent("contextmenu", { bubbles: true }));
  await expect.element(page.getByRole("menuitem", { name: "Open Burrow" })).toHaveFocus();
  key("ArrowDown");
  await expect.element(page.getByRole("menuitem", { name: "Turn sharing on" })).toHaveFocus();
  await page.getByRole("menuitem", { name: "Turn sharing on" }).click();
  await expect.element(button(/Office · Sharing on/)).toBeInTheDocument();
  key("ContextMenu");
  await page.getByRole("menuitem", { name: "Quit" }).click();
  await expect.element(trayIcon()).not.toBeInTheDocument();
  await expect.element(button("Start Burrow")).toHaveFocus();
});

it("offers a way back only when the pointer is away and reviews a request on demand", async () => {
  await sample("away");
  await trayIcon().click();
  await button("Bring the pointer back").click();
  await expect.element(button("Bring the pointer back")).not.toBeInTheDocument();
  await sample("pair");
  await expect.element(page.getByRole("textbox", { name: "Pairing code" })).not.toBeInTheDocument();
  await button("Review").click();
  await expect.element(page.getByRole("textbox", { name: "Pairing code" })).toHaveFocus();
  await button("Decline").click();
  await expect.element(button("Review")).not.toBeInTheDocument();
});

it("keeps a problem quiet until the icon is opened", async () => {
  await sample("service");
  await expect.element(panel()).not.toBeInTheDocument();
  await button(/Burrow · Office · Service stopped/).click();
  await expect.element(page.getByRole("switch", { name: "Sharing" })).toBeDisabled();
  await expect.element(panel().getByText("Service stopped")).toBeVisible();
});

it("keeps Burrow in the tray after both closes and explains only the first", async () => {
  for (const first of [true, false]) {
    await trayIcon().click();
    await button("Open Burrow").click();
    await button("Close desk").click();
    await expect.element(trayIcon()).toBeVisible();
    if (first) await expect.element(button("Dismiss tip")).toBeVisible();
    else await expect.element(button("Dismiss tip")).not.toBeInTheDocument();
  }
});

it("finds the first-run mark in overflow and keeps the footer visible with a long list", async () => {
  await sample("first");
  await expect.element(trayIcon()).not.toBeInTheDocument();
  await button("Show hidden icons").click();
  await trayIcon().click();
  await expect.element(button("Make this a place")).toBeVisible();
  await sample("many");
  const rows = document.querySelector("[data-anchor=tray-computers]")!;
  expect(rows.scrollHeight).toBeGreaterThan(rows.clientHeight);
  await expect.element(button("Open Burrow")).toBeVisible();
});

it("turns on Remote Desktop only after confirmation and opens it without the desk", async () => {
  await sample("off");
  await trayIcon().click();
  await button("Turn on Remote Desktop to surface-7").click();
  await expect.element(button("Cancel")).toHaveFocus();
  await button("Cancel").click();
  await button("Turn on Remote Desktop to surface-7").click();
  await button("Turn on").click();
  await expect.element(button("Open Remote Desktop to surface-7")).toBeVisible();
  await button("Open Remote Desktop to surface-7").click();
  const user = page.getByLabelText("User name");
  await expect.element(user).toHaveFocus();
  await user.fill("ada");
  await button(/^Sign in/).click();
  await expect.element(page.getByRole("group", { name: "Screen of surface-7" })).toHaveFocus();
  await button("Close Remote Desktop").click();
  await expect.element(panel()).toHaveFocus();
});

it("follows the router while open and drops down from the Mac menu bar", async () => {
  await trayIcon().click();
  await button("Home").click();
  await expect.element(button(/Burrow · Home/)).toBeVisible();
  await button("Outside").click();
  await expect.element(button(/Burrow · Outside/)).toBeVisible();
  await expect.element(page.getByRole("switch", { name: "Sharing" })).toBeDisabled();
  await expect.element(button("Open Remote Desktop to surface-7")).toBeVisible();
  const rect = () => panel().element().getBoundingClientRect();
  const mark = () => trayIcon().element().getBoundingClientRect();
  expect(rect().bottom).toBeLessThan(mark().top);
  await button("macOS").click();
  expect(rect().top).toBeGreaterThan(mark().bottom);
});
