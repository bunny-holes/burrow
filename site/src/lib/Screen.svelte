<script lang="ts">
  import { m } from "#lib/paraglide/messages.js";
  import { untrack } from "svelte";
  import { Desk, LayoutView, setDesk, Icon, spaced } from "./draft";

  let { state }: { state: "alone" | "waiting" | "paired" } = $props();
  const desk = setDesk(new Desk());
  const initial = untrack(() => state);
  if (initial === "alone") {
    desk.machines = desk.machines.filter((m) => m.status === "this");
    desk.selectedId = desk.meId;
    desk.found = [];
  } else if (initial === "waiting" && !desk.place("air")) {
    throw new Error("Missing air-13 or a free cell in the draft");
  }
  const waiting = desk.machines.find((machine) => machine.status === "waiting");
</script>

<div class="overflow-x-auto border-t border-hair" data-screen={state}>
  <div class="min-w-[800px] bg-panel" inert>
    <div class="flex items-center gap-3 border-b border-hair px-5 py-3 font-mono text-sm">
      <Icon name="layout" /> {m.desk()}
      <span class="ml-auto flex items-center gap-2"><Icon name="link" />{desk.live}/{desk.peers}</span>
      <span class="flex items-center gap-2"><Icon name="cursor" />{desk.lead?.name}</span>
      <Icon name="pulse" />{desk.worst === null ? "—" : desk.worst + " ms"}
      <Icon name="port" />{desk.port}
      <Icon name="lock" />{desk.live ? "ML-KEM" : "—"}
      <span class="grid size-10 place-items-center bg-accent text-onaccent"><Icon name="power" size={24} /></span>
    </div>
    <div class="p-5">
      <!-- Keep the app specimen intact and give the one visible instruction in the page language. -->
      <div lang="en" class="[&_[data-anchor=hint]]:hidden"><LayoutView staticWidth={800} /></div>
      {#if waiting?.code}
        <p class="mt-4 flex items-center gap-2 text-sm font-medium"><Icon name="link"/>{m.waitingHint({ code: spaced(waiting.code), name: waiting.name })}</p>
      {/if}
    </div>
  </div>
</div>
