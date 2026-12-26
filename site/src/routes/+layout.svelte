<script lang="ts">
  import { m } from "#lib/paraglide/messages.js";
  import "./layout.css";
  import { page } from "$app/state";
  import { localizeHref, locales, getLocale, baseLocale, type Locale } from "#lib/paraglide/runtime.js";
  import display from "../../../design/gpui/assets/fonts/chakra-petch-600.ttf?url";
  import body from "../../../design/gpui/assets/fonts/inter-tight-400.ttf?url";
  import labels from "../../../design/gpui/assets/fonts/jetbrains-mono-500.ttf?url";
  import icon from "../../../crates/burrow/macos/icon.svg?url";
  import type { LayoutProps } from "./$types";
  let { children }: LayoutProps = $props();

  const other = getLocale() === "en" ? "ko" : "en";
  const alternate = (locale: Locale) => new URL(localizeHref(page.url.pathname, { locale }), "https://burrow.xiyo.dev").href;
</script>

<svelte:head>
  {#each [display, body, labels] as font (font)}
    <link rel="preload" href={font} as="font" type="font/ttf" crossorigin="anonymous" />
  {/each}
  <link rel="icon" type="image/svg+xml" href={icon} />
  {#each locales as locale (locale)}
    <link rel="alternate" hreflang={locale} href={alternate(locale)} />
  {/each}
  <link rel="alternate" hreflang="x-default" href={alternate(baseLocale)} />
</svelte:head>

<main class="mx-auto max-w-300 px-[max(4vw,16px)] pt-6 pb-12">
  <nav class="micro mb-5 sm:mb-10 flex flex-wrap items-center gap-x-3 gap-y-3 sm:gap-x-6 border-b border-hair pb-4" aria-label={m.mainNav()}>
    <a href={localizeHref("/")} class="order-first mr-auto flex items-center gap-2 font-display text-xl font-semibold tracking-tight text-ink"><img src={icon} width="44" height="44" alt="" /> {m.brand()}</a>
    <span class={["basis-full sm:hidden"]}></span>
    <a class="link" href={localizeHref("/concept/")}>{m.concept()}</a>
    <a class="link" href={localizeHref("/docs/")}>{m.docs()}</a>
    <a class="link" href={localizeHref("/download/")}>{m.download()}</a>
    <a href={localizeHref(page.url.pathname, { locale: other })} lang={other} hreflang={other} class="cmd cmd-line order-first ml-auto normal-case sm:order-last sm:ml-0" data-sveltekit-reload>{m.otherLanguage()}</a>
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
