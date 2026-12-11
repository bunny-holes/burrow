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
  });
}
