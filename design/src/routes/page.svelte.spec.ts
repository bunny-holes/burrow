import { page } from "vite-plus/test/browser";
import { beforeEach, describe, expect, it } from "vite-plus/test";
import { render } from "vitest-browser-svelte";
import Page from "./+page.svelte";
import "./layout.css";
import { fontsLoaded, frames, moved, snapshot } from "../lib/test/shift";
import { HOLD_MS } from "../lib/components/hold";
import { Desk } from "../lib/desk.svelte";

/**
 * Pressing a button must not move anything around it. Each test takes the boxes of every
 * [data-anchor] element, acts, and expects the boxes and the page height to be unchanged.
 */
async function still(action: () => Promise<unknown>) {
  await frames();
  const before = snapshot();
  const height = document.documentElement.scrollHeight;
  await action();
  await frames(3);
  expect(moved(before, snapshot())).toEqual([]);
  expect(document.documentElement.scrollHeight).toBe(height);
}

/** Like `still`, but the cards may move: every desk has the computer it runs on in the middle. */
async function stillButTheCards(action: () => Promise<unknown>) {
  await frames();
  const before = snapshot();
  const height = document.documentElement.scrollHeight;
  await action();
  await frames(3);
  expect(moved(before, snapshot()).filter((shift) => !shift.startsWith("card-"))).toEqual([]);
  expect(document.documentElement.scrollHeight).toBe(height);
}

/** Like `still`, but the computers may move: at another place they stand elsewhere, and every box around them stays. */
async function stillButTheComputers(action: () => Promise<unknown>) {
  await frames();
  const before = snapshot();
  const height = document.documentElement.scrollHeight;
  await action();
  await frames(3);
  const computers = /^(card|far|reach|silent)-/;
  expect(moved(before, snapshot()).filter((shift) => !computers.test(shift))).toEqual([]);
  expect(document.documentElement.scrollHeight).toBe(height);
}

const button = (name: string | RegExp) =>
  page.getByRole("button", { name, exact: typeof name === "string" });

/** Presses a hold button for longer than HOLD_MS, then lets go. */
async function hold(name: string, ms = HOLD_MS + 150) {
  const el = button(name).element() as HTMLElement;
  el.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
  await new Promise((r) => setTimeout(r, ms));
  el.dispatchEvent(new PointerEvent("pointerup", { bubbles: true }));
}

// A token that names a Skeleton colour that does not exist resolves to nothing, and SVG fills fall back to black.
it("every colour token resolves to a colour", () => {
  const root = getComputedStyle(document.documentElement);
  const tokens = [
    "ground",
    "panel",
    "panel2",
    "plate",
    "onplate",
    "ink",
    "muted",
    "hair",
    "faint",
    "accent",
    "onaccent",
  ];
  const empty = tokens.filter((t) => root.getPropertyValue(`--${t}`).trim() === "");
  expect(empty).toEqual([]);
});

// Cut corners come from corner-shape, which bevels without clipping: a clip-path would also cut away the focus ring.
it("cut buttons bevel their corner without clipping the focus ring", async () => {
  await render(Page);
  const cut = [...document.querySelectorAll<HTMLElement>("button[class*='cut-']")];
  expect(cut.length).toBeGreaterThanOrEqual(2);
  const wrong = cut
    .filter((b) => {
      const s = getComputedStyle(b);
      return (
        s.clipPath !== "none" ||
        (s.borderTopRightRadius === "0px" && s.borderBottomRightRadius === "0px")
      );
    })
    .map((b) => b.getAttribute("aria-label") ?? b.textContent?.trim());
  expect(wrong).toEqual([]);
});

// Icons stand in for words on screen, so every button and switch must still carry its name for screen readers.
it("every icon button has a name", async () => {
  await render(Page);
  const nameless = [...document.querySelectorAll<HTMLElement>("button")]
    .filter((b) => {
      const shown = b.cloneNode(true) as HTMLElement;
      shown.querySelectorAll("[aria-hidden='true']").forEach((n) => n.remove());
      return !b.getAttribute("aria-label") && !shown.textContent?.trim();
    })
    .map((b) => b.outerHTML.slice(0, 80));
  expect(nameless).toEqual([]);
});

for (const width of [1440, 900]) {
  describe(`at ${width}px`, () => {
    beforeEach(async () => {
      await page.viewport(width, 1000);
      history.replaceState(null, "", location.pathname + location.search);
      await render(Page);
      await fontsLoaded();
      await frames(3);
    });

    it("a short press on Stop does not stop, and says to hold", async () => {
      await still(() => hold("Stop", 200));
      await expect
        .element(page.getByRole("status").filter({ hasText: "Keep holding to stop" }))
        .toBeInTheDocument();
      await expect.element(button("Stop")).toBeVisible();
    });

    it("a short press on Start does not start, and says to hold", async () => {
      await hold("Stop");
      await still(() => hold("Start", 200));
      await expect
        .element(page.getByRole("status").filter({ hasText: "Keep holding to start" }))
        .toBeInTheDocument();
      await expect.element(button("Start")).toBeVisible();
    });

    it("holding Stop stops, holding Start starts, and the toolbar stays still", async () => {
      await still(() => hold("Stop"));
      await expect
        .element(page.getByRole("status").filter({ hasText: "Stopped" }))
        .toBeInTheDocument();
      await still(() => hold("Start"));
      await expect
        .element(page.getByRole("status").filter({ hasText: "Sharing with" }))
        .toBeInTheDocument();
    });

    it("looking from the other computer puts it in the middle and keeps the window still", async () => {
      await stillButTheCards(() => button("desk-pc에서 보기").click());
      await expect
        .element(page.getByRole("button", { name: /^desk-pc, column C, row 2, this computer/ }))
        .toBeInTheDocument();
      await expect
        .element(
          page.getByRole("button", {
            name: /^studio-mac, column B, row 2, connected, arranged on studio-mac/,
          }),
        )
        .toBeInTheDocument();
      await stillButTheCards(() => button("studio-mac에서 보기").click());
      await expect
        .element(page.getByRole("button", { name: "desk-pc, column D, row 2, connected" }))
        .toBeInTheDocument();
    });

    it("control moves to the computer whose mouse is used, and nothing moves", async () => {
      await expect
        .element(page.getByRole("button", { name: /^studio-mac, .*in control/ }))
        .toBeInTheDocument();
      const status = page.getByRole("status").filter({ hasText: "Sharing with" });
      const said = status.element().textContent;
      await still(() => button("desk-pc 마우스 잡기").click());
      await expect
        .element(page.getByRole("button", { name: /^desk-pc, .*in control/ }))
        .toBeInTheDocument();
      // Control moves all the time, so the live status line does not read it out.
      expect(status.element().textContent).toBe(said);
      await still(() => button("studio-mac 마우스 잡기").click());
    });

    it("switching tabs keeps the window and the page still", async () => {
      for (const tab of ["Settings", "Log", "Desk"]) {
        await still(() => page.getByRole("tab", { name: new RegExp(tab) }).click());
        await expect
          .element(page.getByRole("tab", { name: new RegExp(tab) }))
          .toHaveAttribute("aria-selected", "true");
      }
    });

    it("selecting computers keeps the inspector still", async () => {
      for (const name of ["thinkpad", "studio-mac", "desk-pc"]) {
        await still(() => page.getByRole("button", { name: new RegExp(`^${name},`) }).click());
      }
    });

    it("Place lights up the free cells, hatches the filled ones, and Cancel puts it back", async () => {
      await still(() => button("Place air-13").click());
      expect(document.querySelectorAll("[data-blocked]").length).toBe(3);
      await expect.element(button("Put air-13 here").first()).toBeInTheDocument();
      await still(() => button("Cancel").click());
      expect(document.querySelectorAll("[data-blocked]").length).toBe(0);
    });

    it("dropping a found computer on a filled cell refuses it and says why", async () => {
      const card = document.querySelector<HTMLElement>(
        "[data-anchor=tray] [data-state=new] [role=presentation]",
      )!;
      const board = document
        .querySelector<HTMLElement>("[data-anchor=board]")!
        .getBoundingClientRect();
      const c = card.getBoundingClientRect();
      const at = (x: number, y: number) => ({
        bubbles: true,
        pointerId: 1,
        button: 0,
        clientX: x,
        clientY: y,
      });
      const mid = at(board.x + board.width * 0.5, board.y + board.height * 0.5);
      await still(async () => {
        card.dispatchEvent(new PointerEvent("pointerdown", at(c.x + 10, c.y + 10)));
        card.dispatchEvent(new PointerEvent("pointermove", mid));
        card.dispatchEvent(new PointerEvent("pointerup", mid));
      });
      await expect
        .element(page.getByRole("status").filter({ hasText: "C2 is taken by studio-mac" }))
        .toBeInTheDocument();
      await expect.element(page.getByRole("button", { name: /^air-13,/ })).not.toBeInTheDocument();
    });

    it("dragging a found computer onto the board puts it in that cell", async () => {
      const card = document.querySelector<HTMLElement>(
        "[data-anchor=tray] [data-state=new] [role=presentation]",
      )!;
      const board = document
        .querySelector<HTMLElement>("[data-anchor=board]")!
        .getBoundingClientRect();
      const c = card.getBoundingClientRect();
      const at = (x: number, y: number) => ({
        bubbles: true,
        pointerId: 1,
        button: 0,
        clientX: x,
        clientY: y,
      });
      await still(async () => {
        card.dispatchEvent(new PointerEvent("pointerdown", at(c.x + 10, c.y + 10)));
        card.dispatchEvent(
          new PointerEvent(
            "pointermove",
            at(board.x + board.width * 0.1, board.y + board.height * 0.15),
          ),
        );
        card.dispatchEvent(
          new PointerEvent(
            "pointerup",
            at(board.x + board.width * 0.1, board.y + board.height * 0.15),
          ),
        );
      });
      await expect
        .element(page.getByRole("button", { name: /^air-13, column A, row 1/ }))
        .toBeInTheDocument();
    });

    it("placing a found computer and undoing it keep the board and the shelf still", async () => {
      await still(() => button("Place air-13").click());
      await still(() => button("Put air-13 here").first().click());
      await expect.element(page.getByRole("button", { name: /^air-13,/ })).toBeInTheDocument();
      await still(() => button("Undo placing air-13").click());
      await expect.element(page.getByRole("button", { name: /^air-13,/ })).not.toBeInTheDocument();
      await expect.element(button("Place air-13")).toBeInTheDocument();
    });

    it("ignoring greys the row out in place, and it can be restored", async () => {
      const row = () => document.querySelector<HTMLElement>("[data-anchor=tray] [data-state]");
      await still(() => button("Ignore air-13").click());
      expect(row()?.dataset.state).toBe("ignored");
      await expect.element(button("Restore air-13")).toBeInTheDocument();
      await still(() => button("Restore air-13").click());
      expect(row()?.dataset.state).toBe("new");
    });

    it("removing asks first, and Cancel keeps the computer", async () => {
      await button("Remove from layout").click();
      await expect.element(page.getByRole("dialog", { name: "Remove desk-pc?" })).toBeVisible();
      await button("Cancel").click();
      await expect.element(page.getByRole("dialog")).not.toBeInTheDocument();
      await expect.element(page.getByRole("button", { name: /^desk-pc,/ })).toBeInTheDocument();
    });

    it("removing after saying yes keeps the board still", async () => {
      await still(async () => {
        await button("Remove from layout").click();
        await page.getByRole("dialog").getByRole("button", { name: "Remove" }).click();
      });
      await expect.element(page.getByRole("button", { name: /^desk-pc,/ })).not.toBeInTheDocument();
      await expect
        .element(page.getByRole("status").filter({ hasText: "is off the layout" }))
        .toBeInTheDocument();
      await expect.element(button("Place desk-pc")).toBeInTheDocument();
    });

    it("a computer asking to pair opens its dialog; a wrong code says so, the right one places it", async () => {
      await button(/짝 요청/).click();
      const dlg = page.getByRole("dialog", {
        name: "pi-zero wants to share this keyboard and mouse",
      });
      await expect.element(dlg).toBeVisible();
      const code = dlg.getByRole("textbox", { name: "Pairing code" });
      const right = new Desk().pairingCode();
      await still(() => code.fill(right === "111111" ? "222222" : "111111"));
      await expect.element(dlg.getByRole("status")).toHaveTextContent("Wrong code. 2 tries left.");
      await code.fill(right);
      await expect.element(page.getByRole("dialog")).not.toBeInTheDocument();
      await expect
        .element(
          page.getByRole("button", {
            name: /^pi-zero, column C, row 3, connected, arranged on pi-zero/,
          }),
        )
        .toBeInTheDocument();
    });

    it("declining a pairing closes its dialog and places nothing", async () => {
      await button(/짝 요청/).click();
      await page.getByRole("dialog").getByRole("button", { name: "Decline" }).click();
      await expect.element(page.getByRole("dialog")).not.toBeInTheDocument();
      await expect.element(page.getByRole("button", { name: /^pi-zero,/ })).not.toBeInTheDocument();
    });

    it("a placed computer shows its code until it answers, and a decline sends it back with a toast", async () => {
      await still(async () => {
        await button("Place air-13").click();
        await button("Put air-13 here").first().click();
      });
      const air = new Desk().found.find((f) => f.machine.id === "air")!.machine;
      const code = (await import("../lib/desk.svelte")).spaced(
        (await import("../lib/desk.svelte")).codeFor(air.fp),
      );
      await expect
        .element(
          page.getByRole("button", {
            name: `air-13, column A, row 1, waiting for its code, code ${code}`,
          }),
        )
        .toBeInTheDocument();
      await expect
        .element(page.getByRole("status").filter({ hasText: `Enter ${code} on air-13 to pair.` }))
        .toBeInTheDocument();
      await still(() => button(/거절/).click());
      await expect.element(page.getByRole("button", { name: /^air-13,/ })).not.toBeInTheDocument();
      await expect
        .element(page.getByRole("status").filter({ hasText: "air-13 declined." }))
        .toBeInTheDocument();
    });

    it("a card arranged on the other computer stays put, and a toast says where it is arranged", async () => {
      const card = page.getByRole("button", { name: /^thinkpad, .*arranged on thinkpad/ });
      await expect.element(card).toBeInTheDocument();
      await still(async () => {
        const el = card.element() as HTMLElement;
        el.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
        el.dispatchEvent(new PointerEvent("pointerup", { bubbles: true }));
      });
      await expect
        .element(page.getByRole("status").filter({ hasText: "This card is arranged on thinkpad" }))
        .toBeInTheDocument();
      await expect
        .element(page.getByRole("button", { name: /^thinkpad, column B, row 2/ }))
        .toBeInTheDocument();
    });

    it("the debug window floats over the window and moves nothing", async () => {
      await still(() => button("Debug window").click());
      const dbg = page.getByRole("dialog", { name: "Debug" });
      await expect.element(dbg).toBeVisible();
      await expect.element(dbg.getByText("desk-pc")).toBeVisible();
      await expect.element(dbg.getByText(/X25519MLKEM768/)).toBeVisible();
      await still(() => button("Close debug window").click());
      await expect.element(dbg).not.toBeInTheDocument();
    });

    it("the debug window moves when its header is dragged", async () => {
      await button("Debug window").click();
      const win = page.getByRole("dialog", { name: "Debug" }).element() as HTMLElement;
      const handle = win.querySelector("[data-anchor=debug-handle]") as HTMLElement;
      const a = win.getBoundingClientRect();
      const at = (x: number, y: number) => ({ bubbles: true, button: 0, clientX: x, clientY: y });
      handle.dispatchEvent(new PointerEvent("pointerdown", at(a.left + 60, a.top + 12)));
      handle.dispatchEvent(new PointerEvent("pointermove", at(a.left - 140, a.top - 90)));
      handle.dispatchEvent(new PointerEvent("pointerup", at(a.left - 140, a.top - 90)));
      await frames();
      const b = win.getBoundingClientRect();
      expect(Math.round(a.left - b.left)).toBe(200);
      expect(Math.round(a.top - b.top)).toBe(102);
      await button("Close debug window").click();
    });

    it("the toolbar shows latency and port, and stopping blanks the latency in place", async () => {
      const bar = document.querySelector<HTMLElement>("[data-anchor=status]")!;
      expect(bar.textContent).toMatch(/\d+ ms/);
      expect(bar.textContent).toContain("24801");
      await still(() => hold("Stop"));
      expect(bar.textContent).not.toMatch(/\d+ ms/);
    });

    it("copying the log keeps the log still", async () => {
      await page.getByRole("tab", { name: /Log/ }).click();
      await still(() => button("Copy log").click());
      await expect.element(button("Copied")).toBeInTheDocument();
    });

    it("a switch is its own action: it applies at once and nothing moves", async () => {
      await page.getByRole("tab", { name: /Settings/ }).click();
      const clip = page.getByRole("switch", { name: "Relative mouse movement" });
      await still(() => clip.click());
      await expect.element(clip).toHaveAttribute("aria-checked", "true");
      const updates = page.getByRole("switch", { name: "Automatic updates" });
      await expect.element(updates).toHaveAttribute("aria-checked", "true");
      await still(() => updates.click());
      await expect.element(updates).toHaveAttribute("aria-checked", "false");
      await expect.element(button("Save")).not.toBeInTheDocument();
    });

    it("the switch for the clipboard notice works only while the clipboard is shared", async () => {
      await page.getByRole("tab", { name: /Settings/ }).click();
      const notice = page.getByRole("switch", { name: "Tell me when it is too big to share" });
      await expect.element(notice).toBeEnabled();
      await still(() => page.getByRole("switch", { name: "Share the clipboard" }).click());
      await expect.element(notice).toBeDisabled();
    });

    it("changing the port asks first, then applies at once", async () => {
      await page.getByRole("tab", { name: /Settings/ }).click();
      await expect.element(page.getByText(/^24800–24809/)).toBeVisible();
      await page.getByRole("radio", { name: "Manual" }).click();
      await expect.element(page.getByRole("dialog", { name: "Change the port?" })).toBeVisible();
      await button("Cancel").click();
      await expect
        .element(page.getByRole("radio", { name: "Auto" }))
        .toHaveAttribute("aria-checked", "true");
      await still(async () => {
        await page.getByRole("radio", { name: "Manual" }).click();
        await page.getByRole("dialog").getByRole("button", { name: "Change" }).click();
      });
      await expect.element(page.getByRole("spinbutton", { name: "Port number" })).toBeVisible();
      await expect
        .element(page.getByRole("status").filter({ hasText: "Port is now 24800" }))
        .toBeInTheDocument();
    });

    // News from outside (found nearby, connected, disconnected, a clipboard too big) is said inside the window, not in
    // a popup of its own.
    const noticeEl = () => document.querySelector<HTMLElement>("[data-notice] button")!;
    const seen = (el: Element | null) => !!el?.checkVisibility({ visibilityProperty: true });
    const box = (anchor: string) =>
      document.querySelector<HTMLElement>(`[data-anchor=${anchor}]`)!.getBoundingClientRect();
    /** Lets the notice finish sliding in or fading out. */
    const settle = () => new Promise((r) => setTimeout(r, 300));

    it("a computer found nearby is announced inside the window, at the top right of the panel", async () => {
      await button("근처에서 발견").click();
      await expect.element(button("pi-zero found nearby. Show the shelf")).toBeVisible();
      await expect
        .element(page.getByRole("status").filter({ hasText: "pi-zero found nearby" }))
        .toBeInTheDocument();
      await settle();
      const n = noticeEl().getBoundingClientRect();
      const win = box("window");
      expect(n.left).toBeGreaterThanOrEqual(win.left);
      expect(n.right).toBeLessThanOrEqual(win.right);
      expect(n.top).toBeGreaterThanOrEqual(win.top);
      expect(n.bottom).toBeLessThanOrEqual(win.bottom);
      expect(n.top).toBeGreaterThanOrEqual(box("toolbar").bottom);
      expect(win.right - n.right).toBeLessThan(40);
      expect([Math.round(n.width), Math.round(n.height)]).toEqual([340, 64]);
    });

    it("showing a notice moves neither the toolbar, the board nor the shelf", async () => {
      const keep = ["toolbar", "board", "tray"];
      const pick = (all: ReturnType<typeof snapshot>) =>
        new Map([...all].filter(([k]) => keep.includes(k)));
      for (const [demo, name] of [
        ["근처에서 발견", "pi-zero found nearby. Show the shelf"],
        ["연결됨", "thinkpad connected. Show it on the desk"],
        ["연결 끊김", "desk-pc disconnected. Show it on the desk"],
      ]) {
        await frames();
        const before = pick(snapshot());
        expect([...before.keys()].sort()).toEqual([...keep].sort());
        await still(async () => {
          await button(demo).click();
          await expect.element(button(name)).toBeVisible();
          await settle();
        });
        expect(moved(before, pick(snapshot()))).toEqual([]);
      }
    });

    it("pressing the notice opens the Desk tab, with pi-zero waiting on the shelf", async () => {
      await page.getByRole("tab", { name: /Settings/ }).click();
      await button("근처에서 발견").click();
      await button("pi-zero found nearby. Show the shelf").click();
      await expect
        .element(page.getByRole("tab", { name: /Desk/ }))
        .toHaveAttribute("aria-selected", "true");
      const shelf = page.getByRole("region", { name: "Found nearby" });
      await expect.element(shelf.getByText("pi-zero", { exact: true })).toBeVisible();
      const card = [
        ...document.querySelectorAll<HTMLElement>("[data-anchor=tray] [data-state]"),
      ].find((el) => el.textContent?.includes("pi-zero"));
      expect(card?.dataset.state).toBe("new");
      await expect.element(shelf).toHaveFocus();
      await expect.poll(() => seen(noticeEl())).toBe(false);
    });

    it("a computer that connects is announced, and pressing the notice selects it on the Desk", async () => {
      await page.getByRole("tab", { name: /Log/ }).click();
      await button("연결됨").click();
      await expect
        .element(page.getByRole("status").filter({ hasText: "thinkpad connected." }))
        .toBeInTheDocument();
      await button("thinkpad connected. Show it on the desk").click();
      await expect
        .element(page.getByRole("tab", { name: /Desk/ }))
        .toHaveAttribute("aria-selected", "true");
      const card = page.getByRole("button", { name: /^thinkpad, .*connected/ });
      await expect.element(card).toHaveAttribute("aria-pressed", "true");
      await expect.element(card).toHaveFocus();
      await expect.element(button("연결됨")).toBeDisabled();
    });

    it("a computer that drops off is announced, and pressing the notice selects it on the Desk", async () => {
      await page.getByRole("button", { name: /^studio-mac,/ }).click();
      await page.getByRole("tab", { name: /Settings/ }).click();
      await button("연결 끊김").click();
      await expect
        .element(page.getByRole("status").filter({ hasText: "desk-pc disconnected." }))
        .toBeInTheDocument();
      await button("desk-pc disconnected. Show it on the desk").click();
      await expect
        .element(page.getByRole("tab", { name: /Desk/ }))
        .toHaveAttribute("aria-selected", "true");
      const card = page.getByRole("button", { name: /^desk-pc, .*offline/ });
      await expect.element(card).toHaveAttribute("aria-pressed", "true");
      await expect.element(card).toHaveFocus();
    });

    it("a clipboard too big to share is announced, and pressing the notice selects its computer on the Desk", async () => {
      await page.getByRole("button", { name: /^studio-mac,/ }).click();
      await page.getByRole("tab", { name: /Log/ }).click();
      await button("클립보드 너무 큼").click();
      await expect
        .element(
          page
            .getByRole("status")
            .filter({ hasText: "desk-pc copied something too big to share." }),
        )
        .toBeInTheDocument();
      await button("desk-pc copied something too big to share. Show it on the desk").click();
      await expect
        .element(page.getByRole("tab", { name: /Desk/ }))
        .toHaveAttribute("aria-selected", "true");
      const card = page.getByRole("button", { name: /^desk-pc, .*connected/ });
      await expect.element(card).toHaveAttribute("aria-pressed", "true");
      await expect.element(card).toHaveFocus();
    });

    // The cursor crossing to another computer happens all the time; it is never news.
    it("control moving to another computer shows no notice and no toast", async () => {
      const toastEl = () => document.querySelector("[data-toast]");
      // The toast is shared by every render; wait out one left over from an earlier test.
      await expect.poll(() => seen(toastEl()), { timeout: 4000 }).toBe(false);
      await button("desk-pc 마우스 잡기").click();
      await button("desk-pc에서 보기").click();
      await button("studio-mac에서 보기").click();
      await button("studio-mac 마우스 잡기").click();
      await settle();
      expect(seen(noticeEl())).toBe(false);
      expect(seen(toastEl())).toBe(false);
      expect(document.querySelector("[data-notice] [role=status]")!.textContent).toBe("");
    });

    const status = (text: string | RegExp) => page.getByRole("status").filter({ hasText: text });

    it("every state of places keeps the boxes of the window where they are", async () => {
      const boxes = [
        "window",
        "toolbar",
        "place",
        "board",
        "tray",
        "inspector",
        "inspector-remote",
        "side",
        "tailscale",
      ];
      for (const [name, says] of [
        ["2 집", "At Home. Sharing with 1 of 3"],
        ["3 밖", "Outside. Nothing is shared on this network"],
        ["4 Tailscale 꺼짐", "At Office. Sharing with 1 of 2"],
        ["4 Tailscale 없음", "At Office. Sharing with 1 of 2"],
        ["7 원격 데스크톱 꺼짐", "Outside. Nothing is shared on this network"],
        ["1 사무실", "At Office. Sharing with 1 of 2"],
      ]) {
        await stillButTheComputers(() => button(name).click());
        await expect.element(status(says)).toBeInTheDocument();
        const layout = snapshot();
        expect([...layout.keys()]).toEqual(expect.arrayContaining(boxes));
        if (width >= 1280) {
          const side = layout.get("side")!;
          const shelf = layout.get("tray")!;
          expect(side.y + side.h).toBeCloseTo(shelf.y + shelf.h, 0);
        }
      }
    });

    it("a new network changes the desk by itself: this computer stays, and the focus goes with its computer", async () => {
      const card = document.querySelector<HTMLElement>("[data-anchor=card-desk]")!;
      const me = snapshot().get("card-studio");
      await stillButTheComputers(async () => {
        button("5 네트워크 바뀜")
          .element()
          .dispatchEvent(new MouseEvent("click", { bubbles: true }));
        card.focus();
        await expect.element(status("The network changed")).toBeInTheDocument();
        await expect.element(button("Place: New network")).toBeInTheDocument();
        await expect.element(status("At Home. Sharing with 1 of 3")).toBeInTheDocument();
        await expect
          .poll(() => document.activeElement?.getAttribute("data-anchor"))
          .toBe("far-desk");
      });
      expect(snapshot().get("card-studio")).toEqual(me);
      await expect
        .element(page.getByRole("button", { name: "surface-7, column B, row 2, connected" }))
        .toBeInTheDocument();
      await expect
        .element(page.getByRole("button", { name: /^desk-pc, column/ }))
        .not.toBeInTheDocument();
      await expect.element(button(/^desk-pc, at Office, Tailscale · \d+ ms$/)).toBeInTheDocument();
    });

    it("outside there is no desk: what is left is the screens that can be opened", async () => {
      await button("3 밖").click();
      const far = page.getByRole("region", { name: "Elsewhere" });
      await expect
        .element(far.getByRole("button", { name: "Open Remote Desktop to desk-pc" }))
        .toBeVisible();
      await expect
        .element(far.getByRole("button", { name: "Open Remote Desktop to surface-7" }))
        .toBeVisible();
      // One that does not answer can only be chosen: there is nothing to press for it.
      const silent = page.getByRole("region", { name: "Not answering" });
      expect(silent.getByRole("button").all().length).toBe(2);
      await expect
        .element(silent.getByRole("button", { name: "thinkpad, at Office, Not answering" }))
        .toBeVisible();
      await expect
        .element(page.getByRole("button", { name: /, column [A-E], row/ }))
        .not.toBeInTheDocument();
      await still(() => far.getByRole("button", { name: /^surface-7, at Home/ }).click());
    });

    it("saying that this is a place too gives it a name and an empty desk", async () => {
      await button("3 밖").click();
      await still(() => button("Make this a place").click());
      const dlg = page.getByRole("dialog", { name: "Make this a place?" });
      const name = dlg.getByRole("textbox", { name: "Name" });
      await expect.element(name).toHaveFocus();
      await still(() => name.fill("office"));
      await expect
        .element(dlg.getByRole("status"))
        .toHaveTextContent("There is already a place named Office.");
      await expect.element(dlg.getByRole("button", { name: "Make place" })).toBeDisabled();
      await name.fill("Studio");
      await stillButTheComputers(async () => {
        await dlg.getByRole("button", { name: "Make place" }).click();
        await expect.element(button("Place: Studio")).toHaveFocus();
      });
      await expect.element(status("At Studio. Sharing with 0 of 0")).toBeInTheDocument();
      await expect
        .element(page.getByRole("button", { name: /^studio-mac, column C, row 2, this computer/ }))
        .toBeInTheDocument();
    });

    it("uses the same silhouette on every tab, in the list and on remote cards", async () => {
      const mark = (root: string) =>
        document.querySelector(`${root} [data-mark]`)?.getAttribute("data-mark");
      for (const tab of ["Settings", "Log", "Desk"]) {
        await page.getByRole("tab", { name: tab }).click();
        expect(mark("#place")).toBe("Steps");
      }
      expect(mark("#side-title + div")).toBe("Ears");
      await button("Place: Office").click();
      expect(mark("#places [aria-current=location]")).toBe("Steps");
      document.querySelector<HTMLElement>("#places")!.hidePopover();
      await button("3 밖").click();
      expect(mark("#place")).toBe("Outside");
      expect(mark("[data-anchor=reach-desk]")).toBe("Steps");
      expect(mark("[data-anchor=silent-kiosk]")).toBe("Ears");
    });

    it("can correct a match by attaching this network to an existing place", async () => {
      await button("Place: Office").click();
      await button("Forget this network").click();
      await expect.element(button("Place: Outside")).toBeInTheDocument();
      await button("Make this a place").click();
      await button("Existing place").click();
      const dlg = page.getByRole("dialog", { name: "Make this a place?" });
      await expect.element(button("Add network")).toBeDisabled();
      await dlg.getByText("Home", { exact: true }).click();
      await button("Add network").click();
      await expect.element(button("Place: Home")).toHaveFocus();
      await button("Place: Home").click();
      await expect.element(page.getByText("Here · 2 networks")).toBeVisible();
    });

    it("asks before deleting and leaves the place intact on Cancel", async () => {
      await button("Place: Office").click();
      await button("Delete Office").click();
      await expect.element(button("Cancel")).toHaveFocus();
      await button("Cancel").click();
      await button("Place: Office").click();
      await button("Delete Office").click();
      await button("Delete place").click();
      await expect.element(button("Place: Outside")).toBeInTheDocument();
      await expect.element(button(/^desk-pc, Tailscale/)).toBeVisible();
    });

    it("edits the mark with the name and reserves every other place's mark", async () => {
      await button("Place: Office").click();
      await button("Rename Office").click();
      await button("Change mark, Steps").click();
      const picker = page.getByRole("dialog", { name: "Choose mark" });
      await expect.element(picker.getByRole("radio", { name: "Ears" })).not.toBeInTheDocument();
      (picker.getByRole("radio", { name: "Kite" }).element() as HTMLElement).click();
      document.getElementById("edit-mark")!.hidePopover();
      await button("Save name and mark").click();
      expect(document.querySelector("#place [data-mark]")?.getAttribute("data-mark")).toBe("Kite");
    });

    it("the places are listed from the toolbar and renamed there, and nothing moves", async () => {
      await still(() => button("Place: Office").click());
      const list = page.getByRole("dialog", { name: "Places" });
      await expect.element(list.getByText("surface-7, kiosk-02, thinkpad")).toBeVisible();
      await still(() => list.getByRole("button", { name: "Rename Office" }).click());
      const field = list.getByRole("textbox", { name: "Name of this place" });
      await field.fill("Home");
      field.element().dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
      await expect
        .element(list.getByRole("status"))
        .toHaveTextContent("This name is already in use.");
      await expect.element(field).toHaveFocus();
      await field.fill("Studio");
      field.element().dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
      await expect.element(list.getByRole("button", { name: "Rename Studio" })).toBeInTheDocument();
      await expect.element(page.getByRole("button", { name: "Place: Studio" })).toBeInTheDocument();
      document.querySelector<HTMLElement>("#places")!.hidePopover();
    });

    it("a laptop taken along keeps its cell, and is listed elsewhere while it is linked", async () => {
      await still(() => button("8 thinkpad를 들고 나감").click());
      await expect
        .element(page.getByRole("button", { name: /^thinkpad, column B, row 2, offline/ }))
        .toBeInTheDocument();
      await expect.element(button(/^thinkpad, at Home, Tailscale · \d+ ms$/)).toBeVisible();
      await expect.element(page.getByText("On 2 desks: Office, Home")).toBeVisible();
    });

    it("without Tailscale the computers elsewhere can't be reached, and sharing here goes on", async () => {
      for (const [demo, says] of [
        [
          "4 Tailscale 꺼짐",
          /Until it is on, other places can't be reached\. Sharing here goes on\./,
        ],
        ["4 Tailscale 없음", /Without it, other places can't be reached\. Sharing here goes on\./],
      ] as const) {
        await button(demo).click();
        await expect.element(page.getByText(says)).toBeVisible();
        await still(() => button("surface-7, at Home, Not reachable").click());
        await expect.element(button("kiosk-02, at Home, Not reachable")).toBeInTheDocument();
        await expect
          .element(page.getByRole("button", { name: /Remote Desktop to/ }))
          .not.toBeInTheDocument();
        await page.getByRole("button", { name: /^desk-pc, column D/ }).click();
        await expect.element(button("Open Remote Desktop to desk-pc")).toBeVisible();
      }
    });

    // The outside card and the inspector both have the button, and at a place the row in the panel has it.
    const actions = (what: string) =>
      page.getByRole("button", { name: `${what} Remote Desktop to surface-7` });

    it("Remote Desktop that is off is turned on after asking, in the same place, and then opens", async () => {
      await button("7 원격 데스크톱 꺼짐").click();
      expect(actions("Turn on").all().length).toBe(2);
      const card = page.getByRole("region", { name: "Elsewhere" });
      const ask = page.getByRole("dialog", { name: "Turn on Remote Desktop to surface-7?" });
      await still(() => card.getByRole("button", { name: /^Turn on Remote/ }).click());
      await expect.element(ask.getByRole("button", { name: "Cancel" })).toHaveFocus();
      await still(() => ask.getByRole("button", { name: "Cancel" }).click());
      expect(actions("Turn on").all().length).toBe(2);

      await card.getByRole("button", { name: /^Turn on Remote/ }).click();
      await still(() => ask.getByRole("button", { name: "Turn on" }).click());
      expect(actions("Turning on…").all().length).toBe(2);
      await expect.element(card.getByText("Turning on…")).toBeVisible();
      await still(async () => {
        await expect
          .element(status("Remote Desktop to surface-7 is on."), { timeout: 4000 })
          .toBeInTheDocument();
      });
      expect(actions("Open").all().length).toBe(2);
      // The focus stayed on the button through all of it.
      await expect.element(card.getByRole("button", { name: /^Open .* surface-7$/ })).toHaveFocus();
    });

    it("the row beside the board offers the same, and a policy or Windows Home only the words", async () => {
      await button(/^surface-7, at Home/).click();
      await still(() => button("꺼짐").click());
      expect(actions("Turn on").all().length).toBe(2);
      for (const [demo, says] of [
        [
          "정책으로 막힘",
          /policy on surface-7 holds Remote Desktop off, so Burrow can't turn it on/,
        ],
        ["Windows Home", /surface-7 has Windows Home, which takes no Remote Desktop connections/],
      ] as const) {
        await still(() => button(demo).click());
        await expect.element(page.getByText(says)).toBeVisible();
        await expect
          .element(page.getByRole("button", { name: /Remote Desktop to surface-7/ }))
          .not.toBeInTheDocument();
      }
    });

    /** Signs in as the window asks, until the other screen has the keyboard. */
    async function signIn(name: string) {
      const win = page.getByRole("dialog", { name: `Remote Desktop to ${name}` });
      await win.getByLabelText("User name").fill("ada");
      await win.getByLabelText("Password").fill("correct horse");
      await still(() => win.getByRole("button", { name: /^Sign in/ }).click());
      await expect.element(win.getByRole("group", { name: `Screen of ${name}` })).toHaveFocus();
    }

    it("the Remote Desktop window asks who signs in, and the password stays nowhere", async () => {
      const open = button("Open Remote Desktop to surface-7");
      await still(() => open.click());
      const win = page.getByRole("dialog", { name: "Remote Desktop to surface-7" });
      const user = win.getByLabelText("User name");
      const password = win.getByLabelText("Password");
      await expect.element(user).toHaveFocus();
      await expect.element(password).toHaveAttribute("type", "password");
      await expect.element(win.getByRole("button", { name: "Send Ctrl+Alt+Del" })).toBeDisabled();
      // Without a name nobody signs in.
      await win.getByRole("button", { name: /^Sign in/ }).click();
      await expect.element(user).toHaveFocus();
      await password.fill("correct horse");
      await user.fill("ada");
      await win.getByRole("button", { name: /^Sign in/ }).click();
      await expect.element(password).toHaveValue("");
      await win.getByRole("button", { name: "Close Remote Desktop" }).click();
      await open.click();
      await expect.element(user).toHaveFocus();
      await win.getByRole("button", { name: "Close Remote Desktop" }).click();
    });

    it("the Remote Desktop window opens over the desk, takes the focus and gives it back", async () => {
      const open = button("Open Remote Desktop to surface-7");
      await still(() => open.click());
      const win = page.getByRole("dialog", { name: "Remote Desktop to surface-7" });
      await signIn("surface-7");
      await expect.element(win.getByText(/^Home · Tailscale · \d+ ms$/)).toBeVisible();
      const screen = document.querySelector<HTMLElement>("[data-anchor=remote-screen]")!;
      expect(screen.scrollWidth).toBe(screen.clientWidth);
      expect(screen.scrollHeight).toBe(screen.clientHeight);
      await expect.element(win.getByRole("radiogroup")).not.toBeInTheDocument();
      await still(() => win.getByRole("button", { name: "Send Ctrl+Alt+Del" }).click());
      await expect
        .element(win.getByRole("status"))
        .toHaveTextContent("Sent Ctrl+Alt+Del to surface-7.");
      await win.getByRole("button", { name: "Close Remote Desktop" }).click();
      await expect.element(win).not.toBeInTheDocument();
      await expect.element(open).toHaveFocus();
    });

    it("the first Remote Desktop window says once how to get the keyboard back, and those keys do it", async () => {
      const open = button("Open Remote Desktop to surface-7");
      const win = page.getByRole("dialog", { name: "Remote Desktop to surface-7" });
      const screen = win.getByRole("group", { name: "Screen of surface-7" });
      const says = win.getByText("Your keyboard now types on surface-7.");
      const close = win.getByRole("button", { name: "Close Remote Desktop" });
      await open.click();
      await expect.element(says).not.toBeInTheDocument();
      await signIn("surface-7");
      await expect.element(says).toBeVisible();
      await expect.element(screen).toHaveAccessibleDescription(/left Control \+? ?Shift/);
      const press = (code: string) =>
        screen.element().dispatchEvent(new KeyboardEvent("keydown", { code, bubbles: true }));
      for (const code of ["ControlLeft", "ShiftLeft", "AltLeft"]) press(code);
      await expect.element(screen).toHaveFocus();
      await still(async () => press("MetaLeft"));
      await expect.element(close).toHaveFocus();
      await expect.element(says).not.toBeInTheDocument();
      await close.click();
      await open.click();
      await signIn("surface-7");
      await expect.element(says).not.toBeInTheDocument();
      await close.click();
    });
  });
}
