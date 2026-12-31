<!-- Adapted from bunny-holes/saseon, site/src/lib/Hero.svelte (MIT). -->
<script lang="ts">
  import { m } from "#lib/paraglide/messages.js";
  import { localizeHref } from "#lib/paraglide/runtime.js";
  import desk from "./desk.svg?raw";
  import { Icon } from "./draft";
  let { version, name, tagline, release }: {
    release: { tagName: string; mac: { url: string }; windows?: { url: string } } | null;
    version: string;
    name: string;
    tagline: string[];
  } = $props();
</script>

<header class={["grid items-center gap-7 lg:grid-cols-[2fr_3fr]"]}>
  <div>
    <p class={["micro flex items-center gap-2"]}>
      <span class={["size-2 bg-accent"]}></span>{name} / {m.development({version})}
    </p>
    <h1 class={["my-5 font-display text-[clamp(1.875rem,9vw,3rem)] leading-[1.17] lg:text-[clamp(2rem,3.9vw,3rem)] font-semibold tracking-tight break-keep"]}>
      {#each tagline as line, i (line)}
        <span class={["block", i === 2 && "text-accent-text"]}>{line}</span>
      {/each}
    </h1>
    <p class={["max-w-[40ch] text-lg leading-relaxed text-pretty break-keep"]}>{m.intro()}</p>
    <div class={["mt-6 flex flex-wrap gap-3"]}>
      {#if release}
        <a class={["cmd cmd-primary"]} href={release.mac.url} data-mac-download>
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
            <path d="M12 3v12m-6-6 6 6 6-6M4 16v5h16v-5"/>
          </svg>
          {m.downloadMac()}
        </a>
        {#if release.windows}
          <a class={["cmd cmd-primary"]} href={release.windows.url} data-windows-download>{m.downloadWindows()}</a>
        {/if}
      {:else}
        <a class={["cmd cmd-primary"]} href={localizeHref("/download/")}>{m.getBuild()} <Icon name="arrow" /></a>
      {/if}
      <a class={["cmd cmd-line"]} href="/draft/" rel="external" hreflang="ko">{m.seeDesk()}</a>
    </div>
    {#if release}
      <p class={["mt-4 text-sm text-muted"]}>{release.tagName} ·
        <a class={["link"]} href={localizeHref("/download/")}>{m.installGuide()}</a>
      </p>
      {#if release.tagName === "v2.0.0-next.1"}
        <p class={["mt-2 text-sm text-pretty break-keep"]}>
          <a class={["link"]} href={localizeHref("/changelog/")}>{m.previewWarning()}</a>
        </p>
      {/if}
    {/if}
  </div>
  <div class={["relative order-first overflow-hidden rounded-3xl lg:order-last"]}>
    <input id="pause-desk" type="checkbox" aria-label={m.pauseDesk()} class={["peer sr-only motion-reduce:hidden"]} />
    <div role="img" aria-label={m.deskIllustration()} class={["peer-checked:[--desk-play-state:paused] [&_svg]:h-auto [&_svg]:w-full"]}>
      <!-- The same repository-owned SVG illustrates both READMEs. -->
      {@html desk}
    </div>
    <label for="pause-desk" class={["absolute right-3 bottom-3 grid size-11 cursor-pointer place-items-center rounded-full bg-panel text-ink peer-checked:[&_.pause]:hidden peer-checked:[&_.play]:block peer-focus-visible:ring-4 peer-focus-visible:ring-accent motion-reduce:hidden"]}>
      <span class={["sr-only"]}>{m.pauseDesk()}</span>
      <svg width="18" height="18" viewBox="0 0 18 18" fill="currentColor" aria-hidden="true">
        <path class={["pause"]} d="M3 2h4v14H3zm8 0h4v14h-4z"/>
        <path class={["play hidden"]} d="M4 1l12 8-12 8z"/>
      </svg>
    </label>
  </div>
</header>
