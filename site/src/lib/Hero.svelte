<!-- Adapted from bunny-holes/saseon, site/src/lib/Hero.svelte (MIT). -->
<script lang="ts">
  import Logo from "./Logo.svelte";
  let { version, name, tagline }: {
    version: string;
    name: string;
    tagline: string[];
  } = $props();
</script>

<header class="grid items-center gap-10 lg:grid-cols-[minmax(0,1fr)_minmax(0,410px)]">
  <div>
    <p class="micro flex items-center gap-3"><Logo /> Bunny Holes / {version} / In development</p>
    <h1 class="mt-5 font-display text-[clamp(44px,10vw,104px)] leading-none font-semibold tracking-[0.02em]">
      <span class="inline-block bg-accent pt-3.5 pr-8 pb-2.5 pl-5 text-onaccent cut-br-24">{name}</span>
    </h1>
    <p class="micro mt-4.5 flex flex-wrap items-center gap-2 text-ink">
      {tagline[0]} <span class="h-px w-5 bg-ink"></span> {tagline[1]} <span class="h-1.5 w-10 bg-accent"></span> {tagline[2]}
    </p>
    <p class="mt-6 max-w-135 text-lg">
      Share one keyboard and mouse across computers on the same network. Move the pointer past the edge of one
      screen to keep working on the next.
    </p>
    <p class="mt-3 max-w-135 text-muted">
      The orange card marks the computer you're looking at. Use either computer's own mouse or keyboard
      to take control there.
    </p>
    <nav class="mt-6 flex flex-wrap gap-2.5" aria-label="Quick links">
      <a class="cmd cmd-primary" href="#use">Install and use</a>
      <a class="cmd cmd-line" href="/draft/" rel="external" hreflang="ko">Try the draft (Korean) <span aria-hidden="true">→</span></a>
      <a class="cmd cmd-line" href="/docs/">Docs</a>
    </nav>
  </div>

  <figure class="relative mx-auto w-full max-w-105">
    <svg viewBox="0 0 410 246" class="w-full" aria-hidden="true">
      <g class="stroke-hair [stroke-dasharray:3_4]">
        <path d="M0 42H410 M0 122H410 M0 202H410 M94 0V246 M316 0V246" />
      </g>
      <path d="M6 42H161L182 63V202H6Z" class="fill-accent stroke-ink" />
      <path d="M228 42H383L404 63V202H228Z" class="fill-panel stroke-ink" />
      <path d="M182 122H228" class="stroke-accent stroke-2"/>
      <circle cx="94" cy="122" r="24" class="fill-none stroke-onaccent stroke-4" />
      <circle cx="94" cy="122" r="7" class="fill-onaccent" />
      <circle cx="316" cy="122" r="24" class="fill-none stroke-ink stroke-2" />
      <circle cx="316" cy="122" r="7" class="fill-accent" />
      <path d="M202 113L220 131L211 132L216 143L211 145L206 134L200 140Z" class="fill-ink stroke-ground stroke-2"/>
    </svg>
    <figcaption class="micro grid grid-cols-2 text-center"><span>This computer</span><span>Connected computer</span></figcaption>
  </figure>
</header>
