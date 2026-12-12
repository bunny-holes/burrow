<!-- From bunny-holes/saseon, site/src/lib/Section.svelte (MIT). -->
<script lang="ts">
  import type { Snippet } from "svelte";

  let { id, title, children }: { id: string; title: string; children: Snippet } = $props();
</script>

<section aria-labelledby={id} class="mt-16">
  <h2 {id} class="micro mb-4 flex items-center gap-3 after:h-px after:flex-1 after:bg-hair">{title}</h2>
  {@render children()}
</section>
