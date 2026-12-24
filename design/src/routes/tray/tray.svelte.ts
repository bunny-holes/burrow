import { Desk } from "../../lib/desk.svelte";
import { BETWEEN_MS } from "../../lib/components/travel.svelte";

export const problems = {
  service: ["Service stopped", "Start the Burrow service on this computer to reconnect."],
  version: ["Different builds", "Update the window and service to the same build."],
  permission: [
    "Input access needed",
    "Allow Burrow to control the keyboard and mouse in system settings.",
  ],
} as const;
export type Problem = keyof typeof problems;
export type Network = "office" | "home" | "guest";

/** The desktop supplies events that ordinarily come from the OS. */
export class Tray {
  readonly desk = Desk.fromScene("office");
  problem = $state<Problem | null>(null);
  pointerId = $state<string | null>(null);
  pointer = $derived(
    this.desk.sharing
      ? this.desk.machines.find((m) => m.id === this.pointerId && m.status === "connected")
      : undefined,
  );
  name = $derived(this.desk.between ? "Checking network" : (this.desk.here?.name ?? "Outside"));
  issue = $derived(this.problem ? problems[this.problem] : undefined);
  canShare = $derived(
    !this.problem && this.desk.running && !this.desk.outside && !this.desk.between,
  );
  tip = $derived(
    [
      "Burrow",
      this.name,
      this.issue?.[0] ?? (this.desk.sharing ? "Sharing on" : "Sharing off"),
      this.pointer && "Pointer on " + this.pointer.name,
      this.desk.pairing && "Pairing request",
    ]
      .filter(Boolean)
      .join(" · "),
  );

  platform(mac: boolean) {
    if (this.desk.me) this.desk.me.os = mac ? "macOS" : "Windows 11";
    for (const p of this.desk.places) {
      const me = p.machines.find((m) => m.id === this.desk.meId);
      if (me) me.os = mac ? "macOS" : "Windows 11";
    }
  }

  setSharing(enabled: boolean) {
    if (!this.canShare) return;
    this.desk.sharingEnabled = enabled;
    if (!enabled) {
      this.pointerId = null;
      this.desk.takeControl(this.desk.meId);
    }
  }

  report(problem: Problem | null) {
    this.problem = problem;
    this.desk.inputAllowed = problem !== "permission";
    this.desk.running = problem !== "service" && problem !== "version";
    if (problem) {
      this.pointerId = null;
      this.desk.pairing = null;
      if (!this.desk.running) this.desk.remoteId = this.desk.turningOnId = null;
    }
  }

  async move(network: Network) {
    if (this.desk.between || this.desk.network === network) return;
    this.pointerId = null;
    this.desk.pairing = null;
    // The tray has no board for cards to travel to. Keep the two lists
    // distinct instead of cross-fading the names of unrelated computers.
    this.desk.leave();
    await new Promise((resolve) => setTimeout(resolve, BETWEEN_MS));
    if (this.desk.between) this.desk.arrive(network);
  }

  /** Reset only for an explicit sample, never while carrying the computer. */
  sample(which: "office" | "first" | "many") {
    this.desk.show("office");
    this.report(null);
    this.pointerId = null;
    this.desk.sharingEnabled = true;
    if (which === "first") {
      this.desk.arrive("guest");
      this.desk.places = [];
      this.desk.selectedId = this.desk.meId;
    } else if (which === "many") {
      const home = this.desk.places.find((p) => p.id === "home")!;
      const sample = home.machines.find((m) => m.id === "surface")!;
      let i = 0;
      for (let row = 0; row < 3; row++) {
        for (let col = 0; col < 5; col++) {
          if (home.machines.some((m) => m.col === col && m.row === row)) continue;
          i++;
          home.machines.push({
            ...sample,
            id: `screen-${i}`,
            name: `screen-${String(i).padStart(2, "0")}`,
            col,
            row,
          });
        }
      }
      this.desk.ping();
    }
  }
}
