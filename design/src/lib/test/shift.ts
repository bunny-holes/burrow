/**
 * Layout-shift checks for browser tests. Elements that must not move carry data-anchor="name".
 * A snapshot records each anchor the user can see (not inside a hidden tab or state) in page
 * coordinates, so scrolling does not count as moving.
 */
export type Boxes = Map<string, { x: number; y: number; w: number; h: number }>;

export function snapshot(root: ParentNode = document): Boxes {
  const out: Boxes = new Map();
  for (const el of root.querySelectorAll<HTMLElement>("[data-anchor]")) {
    if (!el.checkVisibility({ visibilityProperty: true })) continue;
    const r = el.getBoundingClientRect();
    if (r.width === 0 && r.height === 0) continue;
    out.set(el.dataset.anchor!, { x: r.x + scrollX, y: r.y + scrollY, w: r.width, h: r.height });
  }
  return out;
}

/** Anchors visible in both snapshots whose box changed by more than half a pixel. */
export function moved(before: Boxes, after: Boxes, tolerance = 0.5): string[] {
  const out: string[] = [];
  for (const [name, a] of before) {
    const b = after.get(name);
    if (!b) continue;
    const d = { dx: b.x - a.x, dy: b.y - a.y, dw: b.w - a.w, dh: b.h - a.h };
    if (Object.values(d).some((v) => Math.abs(v) > tolerance)) {
      out.push(
        `${name} ${Object.entries(d)
          .filter(([, v]) => Math.abs(v) > tolerance)
          .map(([k, v]) => `${k}=${Math.round(v)}`)
          .join(" ")}`,
      );
    }
  }
  return out;
}

/** Web fonts load when text first needs them; load them up front so a late swap is not mistaken for a shift. */
export async function fontsLoaded(): Promise<void> {
  const faces = [
    '500 16px "Chakra Petch"',
    '600 16px "Chakra Petch"',
    '700 16px "Chakra Petch"',
    '400 16px "Inter Tight"',
    '500 16px "Inter Tight"',
    '600 16px "Inter Tight"',
    '400 16px "JetBrains Mono"',
    '500 16px "JetBrains Mono"',
  ];
  // The font stylesheets arrive over the network; until they do, the faces are unknown and load() returns at once.
  const until = performance.now() + 8000;
  while (performance.now() < until && !faces.every((f) => document.fonts.check(f))) {
    await Promise.all(faces.map((f) => document.fonts.load(f).catch(() => [])));
    await new Promise((r) => setTimeout(r, 50));
  }
  await document.fonts.ready;
  // Subsets (Korean, digits, extended Latin) load as text first uses them: wait until fonts stay quiet.
  let last = performance.now();
  const mark = () => (last = performance.now());
  document.fonts.addEventListener("loading", mark);
  document.fonts.addEventListener("loadingdone", mark);
  while (performance.now() - last < 400 && performance.now() < until + 4000)
    await new Promise((r) => setTimeout(r, 50));
  document.fonts.removeEventListener("loading", mark);
  document.fonts.removeEventListener("loadingdone", mark);
  await document.fonts.ready;
}

export function frames(n = 2): Promise<void> {
  return new Promise((resolve) => {
    const step = (left: number) => (left ? requestAnimationFrame(() => step(left - 1)) : resolve());
    step(n);
  });
}
