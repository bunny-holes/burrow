<script lang="ts">
  import "./layout.css";
  import Logo from "#lib/Logo.svelte";
  import type { LayoutProps } from "./$types";
  let { children }: LayoutProps = $props();
</script>

<main class="mx-auto max-w-300 px-[max(4vw,16px)] pt-6 pb-12">
  <nav class="micro mb-10 flex flex-wrap items-center gap-x-6 gap-y-3 border-b border-hair pb-4" aria-label="Main">
    <a href="/" class="mr-auto flex items-center gap-3 text-ink"><Logo /> Burrow</a>
    <a class="link" href="/concept/">Concept</a>
    <a class="link" href="/docs/">Docs</a>
    <a class="link" href="/download/">Download</a>
  </nav>
  {@render children()}
  <footer class="micro mt-18 flex flex-wrap gap-x-7 gap-y-2 border-t border-hair pt-4.5 [&_a]:link" lang="en">
    <a href="https://burrow.xiyo.dev">burrow.xiyo.dev</a>
    <a href="/docs/">Docs</a>
    <a href="/changelog/">Changelog</a>
    <a href="/draft/" rel="external">Draft</a>
    <a href="https://github.com/bunny-holes/burrow/tree/next">GitHub</a>
    <span>2.0 · GPL-3.0-or-later</span>
  </footer>
</main>
