<script lang="ts">
  import { m } from "#lib/paraglide/messages.js";
  import { Desk, Icon, PlaceMark, PORTS, Ring, Swap, Toggle, spaced } from "#lib/draft.js";

  let { title }: { title: string } = $props();
  const desk = new Desk();
  // The draft at a place, for the notes about places: the app has none yet, so the other notes keep to the plain desk.
  const placed = Desk.fromScene("office");
  const [linked, silent] = placed.elsewhere.map((far) => far.machine);
  const labels = {on:m.connected(), off:m.offline()};
</script>

<div data-example={title} inert class="flex min-h-20 flex-wrap items-center justify-center gap-3 border border-faint bg-panel2 px-3 py-4 font-mono text-sm">
  {#if title === "Lines"}
    <Ring kind="this" size={32}/><span class="h-px w-12 bg-ink"></span><Ring kind="live"/>
    <span class="w-12 border-t border-dashed border-hair"></span><Ring kind="offline"/>
  {:else if title === "Corners"}
    <div class="flex items-center gap-6 border border-ink bg-panel p-2 cut-tr-16">
      <span class="cmd cmd-line">{m.cancel()}</span><span class="cmd cmd-line size-9 px-0 cut-tr-9"><Icon name="close"/></span>
    </div>
  {:else if title === "A steady layout"}
    {#each ["on","off"] as value (value)}
      <span class="border border-hair bg-panel p-2"><Swap {value} options={labels}/></span>
    {/each}
  {:else if title === "Equal peers"}
    <span class="border border-ink bg-accent p-2 text-onaccent cut-tr-9">{desk.me?.name}</span>
    <Icon name="link"/>
    <span class="flex items-center gap-1 border border-ink bg-panel p-2 cut-tr-9">{desk.selected?.name}<Icon name="cursor"/></span>
  {:else if title === "Symbols"}
    <Icon name="clipboard" size={24}/><span class="bg-plate px-2 py-1 text-xs text-onplate">{m.share()}</span>
  {:else if title === "Encryption"}
    <Icon name="lock"/>ML-KEM <span class="h-6 w-px bg-hair"></span><Icon name="lock"/>X25519
  {:else if title === "Settings"}
    <Icon name="clipboard"/>{m.share()} <Toggle checked label={m.share()}/>
  {:else if title === "At a glance"}
    <Icon name="link"/>{desk.live}/{desk.peers} <Icon name="cursor"/>{desk.lead?.name}
    <Icon name="pulse"/>{desk.worst} ms <Icon name="port"/>{desk.port} <Icon name="lock"/>ML-KEM
  {:else if title === "Ports"}
    <span class="micro">{m.auto()}</span><Icon name="port"/>{PORTS[0]}–{PORTS.at(-1)}
  {:else if title === "Plates"}
    <span class="size-12 border border-ink bg-accent cut-tr-9"></span>
    <span class="size-12 border border-ink bg-panel cut-tr-9"></span>
    <span class="size-12 border border-ink hatch cut-tr-9"></span>
  {:else if title === "Found nearby"}
    <span class="flex items-center gap-3 border border-accent bg-panel p-2 cut-tr-9"><Ring kind="new"/>{desk.newcomers[0].machine.name}</span>
    <Icon name="close"/><Icon name="arrow" class="-rotate-90"/>
  {:else if title === "Pairing"}
    <span class="relative flex items-center gap-3 border border-dashed border-ink bg-panel p-3 cut-tr-11">
      <span class="absolute -inset-1.5 brackets"></span><Icon name="link"/>{spaced(desk.pairingCode())}
    </span>
  {:else if title === "Notices"}
    <span class="flex items-center gap-3 border border-ink bg-panel p-3 cut-tr-9"><Ring kind="live"/>{m.connection({name:desk.selected?.name ?? ""})}</span>
  {:else if title === "Places"}
    {#each placed.places as place (place.id)}
      <span class="flex items-center gap-2"><span class={["grid size-11 place-items-center cut-tr-9", place === placed.here ? "bg-accent text-onaccent" : "border border-hair"]}><PlaceMark mark={place.mark} size={32}/></span>{place.name}</span>
    {/each}
  {:else if title === "Elsewhere"}
    <span class="flex items-center gap-2"><Ring kind="live"/>{linked.name}</span><span class="flex items-center gap-1.5 text-muted"><Icon name="tunnel"/>{placed.latency(linked.id)} ms</span>
    <span class="h-6 w-px bg-hair"></span><span class="flex items-center gap-2 text-muted"><Ring kind="offline"/>{silent.name}</span>
  {:else if title === "Remote Desktop"}
    <span class="flex items-center gap-3 border border-ink bg-panel p-2 pr-4 cut-tr-11"><Icon name="remote" size={22}/>{linked.name}<span class="border border-ink px-2 text-xs">Ctrl+Alt+Del</span></span>
  {:else if title === "Hold and confirm"}
    <span class="cmd cmd-line size-10 px-0 text-muted"><Icon name="off"/></span>
    <span class="micro">{m.hold()}</span>
    <span class="cmd cmd-primary size-10 px-0"><Icon name="power"/></span>
  {/if}
</div>
