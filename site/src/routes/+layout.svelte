<script lang="ts">
  import "./layout.css";
  import type { LayoutProps } from "./$types";
  let { children }: LayoutProps = $props();
</script>

<main class="mx-auto max-w-300 px-[max(4vw,16px)] pt-[clamp(28px,4vw,64px)] pb-12">
  {@render children()}
  <footer class="micro mt-18 flex flex-wrap gap-x-7 gap-y-2 border-t border-hair pt-4.5 [&_a]:link" lang="en">
    <a href="/">Burrow</a>
    <a href="/docs/">Docs</a>
    <a href="/changelog/">Changelog</a>
    <a href="/draft/" rel="external">Draft</a>
    <a href="https://github.com/bunny-holes/burrow/tree/next">GitHub</a>
    <span>2.0 · GPL-3.0-or-later</span>
  </footer>
</main>
