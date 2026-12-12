<!-- Adapted from bunny-holes/saseon, site/src/lib/Hero.svelte (MIT). -->
<script lang="ts">
  import { Desk, DeskLine, Ring, setDesk } from "./draft";
  let { version, name, tagline }: {
    version: string;
    name: string;
    tagline: string[];
  } = $props();
  setDesk(new Desk());
</script>

<header class="grid items-end gap-x-10 gap-y-6 lg:grid-cols-[minmax(0,46%)_1fr]">
  <div>
    <p class="micro mb-4">Burrow / {version} / In development</p>
    <h1 class="inline-block border border-accent bg-accent px-6 pt-3 pb-2 font-display text-[clamp(40px,7vw,88px)] leading-none font-semibold tracking-[0.02em] text-onaccent cut-br-24">{name}</h1>
    <p class="micro mt-4 flex flex-wrap items-center gap-2 text-ink!">
      {tagline[0]} <span class="h-px w-5 bg-ink"></span> {tagline[1]} <span class="h-1.5 w-10 bg-accent"></span> {tagline[2]}
    </p>
    <p class="mt-5 max-w-[48ch] text-lg">
      Share one keyboard and mouse across computers on your local network.
      Move the pointer through the edge of one screen and keep typing on the next.
    </p>
    <div class="mt-6 flex flex-wrap gap-3">
      <a class="cmd cmd-primary" href="/download/">Download Burrow</a>
      <a class="cmd cmd-line" href="#screens">See the desk</a>
    </div>
  </div>
  <figure class="relative">
    <DeskLine staticWidth={524} />
    <figcaption class="mt-3 flex flex-wrap justify-center gap-x-5 gap-y-2 border-t border-hair pt-4 text-sm">
      <span class="flex items-center gap-2"><Ring kind="offline" />Offline</span>
      <span class="flex items-center gap-2"><Ring kind="this" />This computer</span>
      <span class="flex items-center gap-2"><Ring kind="live" />Connected</span>
    </figcaption>
  </figure>
</header>
