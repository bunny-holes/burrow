<script lang="ts">
  import { m } from "#lib/paraglide/messages.js";
  import { localizeHref } from "#lib/paraglide/runtime.js";
  import Hero from "#lib/Hero.svelte";
  import Section from "#lib/Section.svelte";
  import Note from "#lib/Note.svelte";
  import Panel from "#lib/Panel.svelte";
  import Screen from "#lib/Screen.svelte";
  import { Icon } from "#lib/draft.js";
  import type { PageProps } from "./$types";

  let { data }: PageProps = $props();
  const screens = [
    ["paired", m.onDesk(), m.pairedCaption()],
    ["alone", m.firstStart(), m.aloneCaption()],
    ["waiting", m.pairing(), m.waitingCaption()],
  ] as const;
  const platforms = [
    [m.mac(), m.macFeatures()],
    [m.windows(), m.winFeatures()],
    [m.linux(), m.linuxFeatures()],
  ];
  const features = [
    [
      "nearby",
      m.findTitle(),
      m.findBody(),
      "pairing",
    ],
    [
      "cursor",
      m.switchTitle(),
      m.switchBody(),
      "desk",
    ],
    [
      "clipboard",
      m.copyTitle(),
      m.copyBody(),
      "clipboard",
    ],
  ] as const;
</script>

<svelte:head>
  <title>{m.homeTitle()}</title>
  <meta
    name="description"
    content={m.homeDescription()}
  />
</svelte:head>

<Hero version={data.version} name={data.name} tagline={data.tagline} />
<Section id="features" title={m.featuresTitle()}>
  <div class="grid gap-4 md:grid-cols-3">
    {#each features as [icon, title, body, slug] (slug)}
      <Panel as="article" marks class="p-6">
        <p class="micro flex items-center gap-2"><span class="h-1.5 w-7 bg-accent"></span><Icon name={icon} /></p>
        <h3 class="my-3 text-xl font-semibold"><a class="link" href={localizeHref(`/docs/${slug}/`)}>{title}</a></h3>
        <p class="text-muted">{body}</p>
      </Panel>
    {/each}
  </div>
</Section>

<Section id="screens" title={m.screensTitle()}>
  <p class="mb-5 max-w-[72ch]">{m.screensIntro()}
    <a class="link" href="/draft/" rel="external" hreflang="ko">{m.tryControls()}</a>
  </p>
  <div class="grid gap-3">
    {#each screens as [state, title, caption] (state)}
      <details class="border border-ink bg-panel cut-tr-16" open={state === "paired"}>
        <summary class="cursor-pointer px-5 py-4 font-display text-lg font-semibold marker:text-accent-text">
          {title}
          <span class="ml-3 font-sans text-base font-normal text-muted">{caption}</span>
        </summary>
        <Screen {state} />
      </details>
    {/each}
  </div>
  <Note>
    {m.controlNote()}
    <a href={localizeHref("/concept/")}>{m.reading()}</a> ·
    <a href="https://github.com/bunny-holes/burrow/blob/next/design/UI.md#porting-the-draft">{data.uiTitle}</a>
  </Note>
</Section>

<Section id="platforms" title={m.platformsTitle()}>
  <Panel class="divide-y divide-faint px-6">
    {#each platforms as [name, body] (name)}
      <div class="grid items-baseline gap-2 py-4 sm:grid-cols-[10rem_1fr]">
        <h3 class="font-display text-xl font-semibold">{name}</h3><p class="text-muted">{body}</p>
      </div>
    {/each}
  </Panel>
  <Note>
    {m.testing()}
  </Note>
</Section>

<Section id="download" title={m.download()}>
  <Panel marks class="flex flex-wrap items-center justify-between gap-5 p-6">
    <p class="max-w-[62ch]">{m.versions()}</p>
    <a class="cmd cmd-primary" href={localizeHref("/download/")}>{m.byPlatform()} <Icon name="arrow" /></a>
  </Panel>
</Section>
<Section id="read" title={m.resources()}>
  <nav class="flex flex-wrap gap-3" aria-label={m.resourcesNav()}>
    <a class="cmd cmd-line" href={localizeHref("/docs/")}>{m.documentation()}</a>
    <a class="cmd cmd-line" href={localizeHref("/changelog/")}>{m.changelog()}</a>
    <a class="cmd cmd-line" href="/draft/" rel="external" hreflang="ko">{m.draftLink()}</a>
  </nav>
  <Note>{m.sample()}</Note>
</Section>
