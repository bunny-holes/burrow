import type { Desk, Far, Machine } from "../desk.svelte";

/** How a computer at another place is reached, or why it is not: the same words wherever it is shown. */
export function reachText(desk: Desk, f: Far): string {
  if (f.reach === "none") return "Not reachable";
  if (f.reach === "silent") return "Not answering";
  const ms = desk.latency(f.machine.id);
  return ms === null ? "Tailscale" : `Tailscale · ${ms} ms`;
}

/** Its name, the place it is listed under when there is one, and how it is reached: what a screen reader says. */
export function farName(desk: Desk, f: Far): string {
  return [f.machine.name, f.place && `at ${f.place.name}`, reachText(desk, f)]
    .filter(Boolean)
    .join(", ");
}

/** Why there is no Remote Desktop to open or to turn on: said in words, and only where a computer is described. */
export function remoteNote(desk: Desk, m: Machine): string {
  // Between two networks nothing is linked for a moment, which is not worth a word here.
  if (m.id === desk.meId || desk.between) return "";
  switch (desk.remote(m.id)) {
    case "heldOff":
      return `An administrator's policy on ${m.name} holds Remote Desktop off, so Burrow can't turn it on.`;
    case "noHost":
      return `${m.name} has Windows Home, which takes no Remote Desktop connections.`;
    case "unknown":
      return `Whether Remote Desktop is on shows once ${m.name} is connected.`;
    case "never":
      return "Remote Desktop opens Windows computers only.";
    default:
      return "";
  }
}

/** Names in a sentence: "a", "a and b", "a, b, and c". */
export function listed(names: string[]): string {
  return new Intl.ListFormat("en").format(names);
}
