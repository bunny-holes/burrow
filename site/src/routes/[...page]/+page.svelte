<script lang="ts">
  import Panel from "#lib/Panel.svelte";
  import type { PageProps } from "./$types";

  let { data }: PageProps = $props();
</script>

<svelte:head>
  <title>{data.title} · Burrow</title>
</svelte:head>

<div lang="en" class="mx-auto max-w-220">
  <Panel marks class="p-[clamp(20px,5vw,64px)]">
    <article class="document">
      {@html data.html}
    </article>
  </Panel>
</div>
