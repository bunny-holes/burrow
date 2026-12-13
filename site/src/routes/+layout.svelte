<script lang="ts">
  import { m } from "#lib/paraglide/messages.js";
  import "./layout.css";
  import { page } from "$app/state";
  import { localizeHref, locales, getLocale, baseLocale, type Locale } from "#lib/paraglide/runtime.js";
  import Logo from "#lib/Logo.svelte";
  import type { LayoutProps } from "./$types";
  let { children }: LayoutProps = $props();

  const other = getLocale() === "en" ? "ko" : "en";
  const alternate = (locale: Locale) => new URL(localizeHref(page.url.pathname, { locale }), "https://burrow.xiyo.dev").href;
</script>

<svelte:head>
  {#each locales as locale (locale)}
    <link rel="alternate" hreflang={locale} href={alternate(locale)} />
  {/each}
  <link rel="alternate" hreflang="x-default" href={alternate(baseLocale)} />
</svelte:head>

<main class="mx-auto max-w-300 px-[max(4vw,16px)] pt-6 pb-12">
  <nav class="micro mb-10 flex flex-wrap items-center gap-x-6 gap-y-3 border-b border-hair pb-4" aria-label={m.mainNav()}>
    <a href={localizeHref("/")} class="mr-auto flex items-center gap-3 text-ink"><Logo /> {m.brand()}</a>
    <a class="link" href={localizeHref("/concept/")}>{m.concept()}</a>
    <a class="link" href={localizeHref("/docs/")}>{m.docs()}</a>
    <a class="link" href={localizeHref("/download/")}>{m.download()}</a>
    <a href={localizeHref(page.url.pathname, { locale: other })} lang={other} hreflang={other} class="cmd cmd-line normal-case" data-sveltekit-reload>{m.otherLanguage()}</a>
  </nav>
  {@render children()}
  <footer class="micro mt-18 flex flex-wrap gap-x-7 gap-y-2 border-t border-hair pt-4.5 [&_a]:link">
    <a href={localizeHref("/")}>{m.siteName()}</a>
    <a href={localizeHref("/docs/")}>{m.docs()}</a>
    <a href={localizeHref("/changelog/")}>{m.changelog()}</a>
    <a href="/draft/" rel="external">{m.draft()}</a>
    <a href="https://github.com/bunny-holes/burrow/tree/main">{m.github()}</a>
    <span>{m.licence()}</span>
  </footer>
</main>
