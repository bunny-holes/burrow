<!-- From bunny-holes/saseon, site/src/lib/Panel.svelte (MIT). -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { ClassValue } from "svelte/elements";
  import Marks from "./Marks.svelte";

  let {
    as = "div",
    marks = false,
    class: extra = "",
    style,
    children,
  }: { as?: string; marks?: boolean; class?: ClassValue; style?: string; children: Snippet } = $props();
</script>

<!-- A box of the line language: a hairline round the panel colour, the top-right corner cut. -->
<svelte:element this={as} class={["relative border border-hair bg-panel cut-tr-14", extra]} {style}>
  {#if marks}<Marks />{/if}
  {@render children()}
</svelte:element>
