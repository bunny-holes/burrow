<!-- From bunny-holes/saseon, site/src/lib/Step.svelte (MIT). -->
<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    number,
    label,
    title,
    text,
    children,
  }: { number: string; label: string; title: string; text: Snippet; children: Snippet } = $props();
</script>

<li class="grid items-start gap-x-8 gap-y-5 lg:grid-cols-[minmax(0,320px)_minmax(0,1fr)]">
  <div>
    <p class="micro"><span class="mr-1 text-ink">{number}</span> {label}</p>
    <h3 class="my-2 font-display text-2xl leading-tight font-semibold">{title}</h3>
    <p class="text-[15px] text-muted [&_code]:text-ink">{@render text()}</p>
  </div>
  <div class="grid gap-4">{@render children()}</div>
</li>
