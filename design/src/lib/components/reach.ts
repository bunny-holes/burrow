import type { Desk, Far } from "../desk.svelte";

/** How a computer at another place is reached, or why it is not: the same words wherever it is shown. */
export function reachText(desk: Desk, f: Far): string {
  if (desk.wakingId === f.machine.id) return "Turning on";
  if (f.reach === "none") return "Not reachable";
  if (f.reach === "silent") return "Not answering";
  const ms = desk.latency(f.machine.id);
  return ms === null ? "Tailscale" : `Tailscale · ${ms} ms`;
}
