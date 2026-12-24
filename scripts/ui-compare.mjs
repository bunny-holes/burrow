#!/usr/bin/env node
// Compares the app with the Svelte draft, part by part, in light and dark. `cargo xtask compare` runs it, after it drew every
// Library story to a PNG (the ignored test `story_pictures`, macOS only). This script
//
// 1. starts the draft with `vp dev` and captures each part by its `data-anchor` with Playwright, at device scale 2;
// 2. puts the draft's picture and the app's picture of each pair side by side.
//
// The pictures stay under `target/ui-compare/` and are never committed:
//   app/    one picture of each story, `<story>-<light|dark>.png`
//   draft/  one picture of each part of the draft, `<shot>-<light|dark>.png`
//   side/   the draft on the left and the app on the right, `<story>-<light|dark>.png`

import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { createRequire } from 'node:module';
import { createServer } from 'node:net';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const designDir = join(root, 'design');
const out = join(root, 'target', 'ui-compare');
const dirs = { app: join(out, 'app'), draft: join(out, 'draft'), side: join(out, 'side') };

// One that nobody uses now: any fixed port may be taken by another program.
const PORT = await new Promise((resolve, reject) => {
  const probe = createServer();
  probe.once('error', reject);
  probe.listen(0, 'localhost', () => {
    const { port } = probe.address();
    probe.close(() => resolve(port));
  });
});
const SCHEMES = ['light', 'dark'];

// The draft's HOLD_MS (design/src/lib/components/hold.ts): how long its run button must be held down to act.
const HOLD_MS = 800;

// Each part of the draft to capture: its name, the anchor, and the tab to open first. With `hold`, the element with that
// id is held down first, which is how the draft stops sharing; so a shot that holds goes last, since what it changes
// stays changed for the shots after it. With `selector`, the shot is of the element it matches rather than of the
// `data-anchor`: a tip has no anchor. With `hover`, the pointer rests on the element it matches first, since that is
// what shows a tip. With `press`, the element it matches (or each of a list, in turn) is pressed first and the pointer
// put away, which changes the draft's state, so a shot that presses goes last too. One of the list may instead be a field
// and the text to put in it, or what to wait for until it is there. With `after`, the element it matches (or each of a
// list) is pressed once the picture is taken, to put the draft back as it was for the shots after it.
const OPEN_REMOTE = 'button[aria-label="Open Remote Desktop to desk-pc"]';
const SIGN_IN = [
  { field: '[data-anchor=remote-sign-in] input >> nth=0', text: 'ada' },
  '[data-anchor=remote-sign-in] button[type=submit]',
  { until: '[data-anchor=remote-screen]' },
];
const CLOSE_REMOTE = 'button[aria-label="Close Remote Desktop"]';
const SHOTS = [
  { name: 'window', anchor: 'window', tab: 'layout' },
  { name: 'toolbar', anchor: 'toolbar', tab: 'layout' },
  { name: 'board', anchor: 'board', tab: 'layout' },
  { name: 'board-dragging', anchor: 'board', tab: 'layout', drag: { from: 'card-desk', to: 'card-thinkpad' } },
  // Pressing air-13's Place button shows where it can go. The pointer then rests on studio-mac's filled cell, the shelf is
  // taken in the same state, and Cancel ends the choosing, so the shots after start from the draft as it opens.
  { name: 'board-picking', anchor: 'board', tab: 'layout', press: 'button[aria-label="Place air-13"]' },
  { name: 'board-picking-taken', anchor: 'board', tab: 'layout', hover: '[aria-label="C2 is taken by studio-mac"]' },
  { name: 'tray-picking', anchor: 'tray', tab: 'layout', after: 'button[aria-label="Cancel"]' },
  { name: 'tray', anchor: 'tray', tab: 'layout' },
  { name: 'hint', anchor: 'hint', tab: 'layout' },
  { name: 'inspector', anchor: 'inspector', tab: 'layout' },
  { name: 'window-settings', anchor: 'window', tab: 'settings' },
  { name: 'window-log', anchor: 'window', tab: 'log' },
  { name: 'tabs', selector: '[role=tablist]', tab: 'layout' },
  { name: 'tabs-settings', selector: '[role=tablist]', tab: 'settings' },
  { name: 'tabs-hover', selector: '[role=tablist]', hover: '[data-anchor=nav-settings]', tab: 'layout' },
  {
    name: 'tip',
    selector: '[data-anchor=status] > div:nth-child(3) span[aria-hidden=true]',
    hover: '[data-anchor=status] > div:nth-child(3)',
    tab: 'layout',
  },
  { name: 'settings', selector: '#panel-settings > div', tab: 'settings' },
  { name: 'log', anchor: 'log', tab: 'log' },
  // The debug window opens over the page and is closed again after its picture. It goes before the shots that change
  // the draft's computers: `toolbar-stopped` stops sharing, which shows thinkpad offline, and `tray-placed` adds air-13.
  {
    name: 'debug',
    selector: '[role=dialog][aria-label=Debug]',
    tab: 'layout',
    press: 'button[aria-label="Debug window"]',
    after: 'button[aria-label="Close debug window"]',
  },
  // Another computer's screen has a window of its own, which floats over the page: each of its shots opens and closes it.
  // How to get the keyboard back is told once, so that goes before the strip.
  { name: 'remote-sign-in', anchor: 'remote-sign-in', tab: 'layout', press: OPEN_REMOTE, after: CLOSE_REMOTE },
  { name: 'remote-told', anchor: 'remote-told', tab: 'layout', press: [OPEN_REMOTE, ...SIGN_IN], after: CLOSE_REMOTE },
  { name: 'remote-strip', anchor: 'remote-strip', tab: 'layout', press: [OPEN_REMOTE, ...SIGN_IN], after: CLOSE_REMOTE },
  // desk-pc is connected and clipboard sharing is on until the later shots change those settings.
  { name: 'notice-clipboard', selector: '[data-notice] > button[data-kind=clipboardTooBig]', tab: 'log',
    press: 'button:has-text("클립보드 너무 큼")', after: '[data-notice] > button' },
  { name: 'toolbar-stopped', anchor: 'toolbar', tab: 'layout', hold: 'run-stop' },
  // The ring floats over the start button that the shot before left stopped; the draft's picture shows the button
  // through the ring's see-through ground.
  { name: 'hold-cursor', selector: 'div[aria-hidden="true"].fixed > svg', tab: 'layout', hover: '#run-start' },
  { name: 'inspector-this-computer', anchor: 'inspector', tab: 'layout', press: '[data-anchor=card-studio]' },
  // The pointer rests on air-13's Ignore button while it is still new.
  { name: 'tray-hover', anchor: 'tray', tab: 'layout', hover: 'button[aria-label="Ignore air-13"]' },
  // Placing air-13 takes two presses: the button under its card, then the cell it is to stand in.
  {
    name: 'tray-placed',
    anchor: 'tray',
    tab: 'layout',
    press: ['button[aria-label="Place air-13"]', 'button[aria-label="Put air-13 here"] >> nth=0'],
  },
  // The ask dialog opens over the page when the port is set to Manual, and Cancel closes it again with the port still
  // Auto, so the shots after it start from the draft's values.
  {
    name: 'ask',
    selector: 'dialog[open]',
    tab: 'settings',
    press: '[role=radio]:has-text("Manual")',
    after: 'dialog button:has-text("Cancel")',
  },
  // A manual port is asked first (the asking window's Change), then not sharing the clipboard dims its notice switch.
  // The presses change the draft's state, so only the toast, which starts from that state, comes after it.
  {
    name: 'settings-changed',
    selector: '#panel-settings > div',
    tab: 'settings',
    press: ['[role=radio]:has-text("Manual")', 'dialog button:has-text("Change")', 'button[aria-label="Share the clipboard"]'],
  },
  // `settings-changed` left the port Manual, so going back to Auto asks first and then shows the toast "Auto".
  {
    name: 'toast',
    selector: '[data-toast] > div',
    tab: 'settings',
    press: ['[role=radio]:has-text("Auto")', 'dialog button:has-text("Change")'],
  },
  // Finding a computer adds pi-zero to the draft's shelf, so this goes after the other shots. The notice goes away
  // after 4 seconds, so the picture is taken right after the press. The two after it change the draft's state too
  // (thinkpad joins and desk-pc drops), so they go at the end.
  { name: 'notice', selector: '[data-notice] > button', tab: 'layout', press: 'button:has-text("근처에서 발견")' },
  { name: 'notice-connected', selector: '[data-notice] > button', tab: 'layout', press: 'button:has-text("연결됨")' },
  { name: 'notice-disconnected', selector: '[data-notice] > button', tab: 'layout', press: 'button:has-text("연결 끊김")' },
];

// Which Library story stands beside which part of the draft. Each step that ports a part adds its pair.
const PAIRS = [
  { story: 'window', shot: 'window' },
  { story: 'shelf-three', shot: 'tray' },
  { story: 'shelf-hover', shot: 'tray-hover' },
  { story: 'shelf-placed', shot: 'tray-placed' },
  { story: 'toolbar-sharing', shot: 'toolbar' },
  { story: 'toolbar-stopped', shot: 'toolbar-stopped' },
  { story: 'hold-cursor', shot: 'hold-cursor' },
  { story: 'tabs-desk', shot: 'tabs' },
  { story: 'tabs-settings', shot: 'tabs-settings' },
  // The tip stands outside the tab strip, so neither picture holds it: this pair shows the icon turned ink under the pointer.
  { story: 'tabs-hover', shot: 'tabs-hover' },
  { story: 'tip', shot: 'tip' },
  { story: 'board', shot: 'board' },
  { story: 'board-dragging', shot: 'board-dragging' },
  { story: 'board-picking', shot: 'board-picking' },
  { story: 'board-picking-taken', shot: 'board-picking-taken' },
  { story: 'shelf-picking', shot: 'tray-picking' },
  { story: 'inspector', shot: 'inspector' },
  { story: 'inspector-this-computer', shot: 'inspector-this-computer' },
  { story: 'settings', shot: 'settings' },
  { story: 'settings-manual', shot: 'settings-changed' },
  { story: 'ask', shot: 'ask' },
  { story: 'toast', shot: 'toast' },
  { story: 'notice-found', shot: 'notice' },
  { story: 'notice-clipboard', shot: 'notice-clipboard' },
  { story: 'notice-connected', shot: 'notice-connected' },
  { story: 'notice-disconnected', shot: 'notice-disconnected' },
  { story: 'log', shot: 'log' },
  { story: 'debug', shot: 'debug' },
  { story: 'remote-sign-in', shot: 'remote-sign-in' },
  { story: 'remote-told', shot: 'remote-told' },
  { story: 'remote-strip', shot: 'remote-strip' },
];

function startDraft() {
  // `vp` starts node children, so the whole process group is stopped later.
  return spawn('vp', ['dev', '--port', String(PORT), '--strictPort'], {
    cwd: designDir,
    detached: true,
    stdio: 'ignore',
  });
}

function stopDraft(server) {
  if (server?.pid === undefined) return;
  try {
    process.kill(-server.pid, 'SIGTERM');
  } catch {
    // The group is already gone.
  }
}

async function waitForDraft(server) {
  const deadline = Date.now() + 30_000;
  let exited = false;
  server.once('exit', () => (exited = true));
  while (Date.now() < deadline) {
    if (exited) throw new Error('vp dev stopped before the draft answered');
    try {
      const response = await fetch(`http://localhost:${PORT}/`);
      if (response.status === 200) return;
    } catch {
      // Not listening yet.
    }
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
  throw new Error(`the draft did not answer on port ${PORT} within 30 seconds`);
}

// Holds the element down for the draft's hold time and a little more, then moves the pointer away so no hover, tip or
// hold ring is in the picture.
async function holdDown(page, id) {
  const box = await page.locator(`#${id}`).boundingBox();
  if (box === null) throw new Error(`#${id} is not drawn, so it cannot be held`);
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.waitForTimeout(HOLD_MS + 150);
  await page.mouse.up();
  await page.mouse.move(0, 0);
}

// Presses the element, or goes through the list in turn, pressing, filling fields and waiting, then moves the pointer
// away so no hover is in the picture.
async function pressOn(page, steps) {
  for (const step of [steps].flat()) {
    if (typeof step === 'string') await page.locator(step).click();
    else if (step.until) await page.locator(step.until).waitFor();
    else await page.locator(step.field).fill(step.text);
  }
  await page.mouse.move(0, 0);
}

// Rests the pointer in the middle of the element for the draft's tip to show: its 150ms wait and 150ms fade are CSS
// transitions, so the picture is taken well after both. Then the pointer goes to the corner, away from everything.
const TIP_SETTLE_MS = 400;

async function hoverOn(page, selector, shoot) {
  const box = await page.locator(selector).boundingBox();
  if (box === null) throw new Error(`${selector} is not drawn, so it cannot be hovered`);
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.waitForTimeout(TIP_SETTLE_MS);
  await shoot();
  await page.mouse.move(0, 0);
}

// Return to the original cell before releasing so the next story sees the same layout.
async function dragCard(page, { from, to }, shoot) {
  const source = await page.locator(`[data-anchor="${from}"]`).boundingBox();
  const target = await page.locator(`[data-anchor="${to}"]`).boundingBox();
  if (!source || !target) throw new Error(`Missing board card for drag from ${from} to ${to}`);
  const moveTo = (box) => page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await moveTo(source);
  await page.mouse.down();
  try {
    await moveTo(target);
    await shoot();
  } finally {
    await moveTo(source);
    await page.mouse.up();
  }
}

async function captureDraft(browser) {
  for (const scheme of SCHEMES) {
    const context = await browser.newContext({
      viewport: { width: 1600, height: 1000 },
      deviceScaleFactor: 2,
      colorScheme: scheme,
      reducedMotion: 'reduce',
    });
    const page = await context.newPage();
    // The scene without places: the desk the app has today.
    await page.goto(`http://localhost:${PORT}/?scene=app`, { waitUntil: 'networkidle' });
    for (const { name, anchor, selector, tab, hold, hover, press, after, drag } of SHOTS) {
      await page.locator(`[data-anchor="nav-${tab}"]`).click();
      // The pointer stays on the tab it pressed, and the draft shows that tab's name over the panel.
      await page.mouse.move(0, 0);
      if (hold) await holdDown(page, hold);
      if (press) await pressOn(page, press);
      const shoot = () =>
        page.locator(selector ?? `[data-anchor="${anchor}"]`).screenshot({
          path: join(dirs.draft, `${name}-${scheme}.png`),
          animations: 'disabled',
        });
      if (drag) await dragCard(page, drag, shoot);
      else if (hover) await hoverOn(page, hover, shoot);
      else await shoot();
      if (after) await pressOn(page, after);
    }
    await context.close();
  }
}

// A PNG's width in pixels, from its header.
const pngWidth = (bytes) => bytes.readUInt32BE(16);

const dataUrl = (bytes) => `data:image/png;base64,${bytes.toString('base64')}`;

function sideBySide(draftBytes, appBytes, draftLabel, appLabel) {
  // The pictures are at scale 2, so half their width in CSS pixels shows them 1:1 on a scale-2 page.
  const figure = (bytes, label) => `
    <figure>
      <figcaption>${label}</figcaption>
      <img src="${dataUrl(bytes)}" style="width:${pngWidth(bytes) / 2}px">
    </figure>`;
  return `<!doctype html><meta charset="utf-8">
    <style>
      body { margin: 0; padding: 16px; background: #808080; display: inline-flex; gap: 24px; align-items: flex-start; }
      figure { margin: 0; }
      figcaption { font: 12px sans-serif; color: #fff; margin-bottom: 6px; }
      img { display: block; }
    </style>
    ${figure(draftBytes, draftLabel)}${figure(appBytes, appLabel)}`;
}

async function putSideBySide(browser) {
  const missing = [];
  let made = 0;
  for (const scheme of SCHEMES) {
    const context = await browser.newContext({
      viewport: { width: 3600, height: 800 },
      deviceScaleFactor: 2,
    });
    const page = await context.newPage();
    for (const { story, shot } of PAIRS) {
      const draftPath = join(dirs.draft, `${shot}-${scheme}.png`);
      const appPath = join(dirs.app, `${story}-${scheme}.png`);
      const absent = [draftPath, appPath].filter((path) => !existsSync(path));
      if (absent.length > 0) {
        missing.push(...absent);
        continue;
      }
      await page.setContent(
        sideBySide(readFileSync(draftPath), readFileSync(appPath), `draft · ${shot}`, `app · ${story}`),
      );
      // The body shrinks to the two pictures, so the capture has no empty margin.
      await page.locator('body').screenshot({ path: join(dirs.side, `${story}-${scheme}.png`) });
      made += 1;
    }
    await context.close();
  }
  return { missing, made };
}

const countFiles = (dir) => readdirSync(dir).length;

for (const dir of [dirs.draft, dirs.side]) {
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
}

// Playwright lives with the draft, not in the repository root.
const { chromium } = createRequire(join(designDir, 'package.json'))('playwright');

let server;
let browser;
let result;
// The draft runs in a process group of its own, so what ends this script does not reach it.
for (const signal of ['SIGHUP', 'SIGINT', 'SIGTERM']) {
  process.once(signal, () => {
    stopDraft(server);
    process.exit(1);
  });
}
try {
  server = startDraft();
  await waitForDraft(server);
  // The installed Google Chrome, as the draft's own tests use.
  browser = await chromium.launch({ channel: 'chrome' });
  await captureDraft(browser);
  result = await putSideBySide(browser);
} finally {
  await browser?.close();
  stopDraft(server);
}

if (result.missing.length > 0) {
  console.error('missing pictures:');
  for (const path of result.missing) console.error(`  ${path}`);
  process.exit(1);
}

console.log(`${countFiles(dirs.app)} app, ${countFiles(dirs.draft)} draft, ${countFiles(dirs.side)} side-by-side pictures`);
for (const [name, dir] of Object.entries(dirs)) console.log(`${name}: ${dir}`);
