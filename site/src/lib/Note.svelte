<!-- From bunny-holes/saseon, site/src/lib/Note.svelte (MIT). -->
<script lang="ts">
  import type { Snippet } from "svelte";

  let { children }: { children: Snippet } = $props();
</script>

<p class="mt-4 max-w-180 text-[15px] text-muted [&_a]:link [&_code]:text-ink">
  {@render children()}
</p>
