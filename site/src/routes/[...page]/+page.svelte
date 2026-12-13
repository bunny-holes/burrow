<script lang="ts">
  import { m } from "#lib/paraglide/messages.js";
  import {getLocale} from "#lib/paraglide/runtime.js";
  import Panel from "#lib/Panel.svelte";
  import type { PageProps } from "./$types";

  let { data }: PageProps = $props();
</script>

<svelte:head>
  <title>{data.changelog ? m.changelog() : data.title} · {m.brand()}</title>
</svelte:head>

<div class="mx-auto max-w-220">
  <Panel marks class="p-[clamp(20px,5vw,64px)]">
    {#if data.changelog && getLocale() === "ko"}<p class="mb-5 border-b border-hair pb-4">{m.englishHistory()}</p>{/if}
    <article class="document" lang={data.changelog ? "en" : getLocale()}>
      {@html data.html}
    </article>
  </Panel>
</div>
