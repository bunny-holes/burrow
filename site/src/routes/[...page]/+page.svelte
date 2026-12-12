<script lang="ts">
  import Logo from "#lib/Logo.svelte";
  import Panel from "#lib/Panel.svelte";
  import type { PageProps } from "./$types";

  let { data }: PageProps = $props();
</script>

<svelte:head>
  <title>{data.title} · Burrow</title>
</svelte:head>

<div lang="en" class="mx-auto max-w-220">
  <nav class="micro mb-6 flex flex-wrap items-center gap-4 [&_a]:link" aria-label="Documentation">
    <a href="/" class="flex items-center gap-3"><Logo /> Burrow</a>
    <a href="/docs/">Docs</a>
    <a href="/changelog/">Changelog</a>
  </nav>
  <Panel marks class="p-[clamp(20px,5vw,64px)]">
    <article class="document">
      {@html data.html}
    </article>
  </Panel>
</div>
