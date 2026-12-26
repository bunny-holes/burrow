<script lang="ts">
  import { m } from "#lib/paraglide/messages.js";
  import { localizeHref } from "#lib/paraglide/runtime.js";
  import FeatureArt from "#lib/FeatureArt.svelte";
  import Hero from "#lib/Hero.svelte";
  import Section from "#lib/Section.svelte";
  import Note from "#lib/Note.svelte";
  import Panel from "#lib/Panel.svelte";
  import Screen from "#lib/Screen.svelte";
  import { Desk, DeskLine, Icon, setDesk } from "#lib/draft.js";
  import type { PageProps } from "./$types";

  let { data }: PageProps = $props();
  setDesk(new Desk());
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
    ["nearby", m.findTitle(), m.findBody(), "pairing"],
    ["cursor", m.switchTitle(), m.switchBody(), "desk"],
    ["clipboard", m.copyTitle(), m.copyBody(), "clipboard"],
  ] as const;
  const additions = [
    ["place", m.placesTitle(), m.placesBody(), m.placesDetail()],
    ["server", m.remoteTitle(), m.remoteBody(), m.remoteDetail()],
    ["vnc", m.vncTitle(), m.vncBody(), m.vncDetail()],
  ] as const;
</script>

<svelte:head>
  <title>{m.homeTitle()}</title>
  <meta
    name="description"
    content={m.homeDescription()}
  />
</svelte:head>

<Hero preview={data.preview} version={data.version} name={data.name} tagline={data.tagline} />
<Section id="features" title={m.featuresTitle()}>
  <div class="grid gap-4 md:grid-cols-3">
    {#each features as [icon, title, body, slug] (slug)}
      <article class={["relative rounded-3xl border border-faint bg-panel p-6 motion-safe:transition-transform motion-safe:hover:-translate-y-1"]}>
        <FeatureArt kind={icon} />
        <h3 class={["mt-5 mb-2 text-xl font-semibold"]}>
          <a class={["flex items-center justify-between gap-2 after:absolute after:inset-0"]} href={localizeHref(`/docs/${slug}/`)}>
            {title}<Icon name="arrow" />
          </a>
        </h3>
        <p class={["text-pretty break-keep text-muted"]}>{body}</p>
      </article>
    {/each}
  </div>
</Section>

<Section id="development" title={m.latestTitle()}>
  <div class={["grid gap-4 md:grid-cols-3"]}>
    {#each additions as [icon, title, body, detail] (icon)}
      <article class={["flex flex-col rounded-3xl bg-plate p-6 text-pretty break-keep text-onplate"]}>
        <span class={["mb-2 flex items-center gap-2 text-sm font-medium"]}>
          <span class={["size-2.5 rounded-full border-2 border-accent", icon !== "vnc" && "bg-accent"]}></span>
          {icon === "vnc" ? m.inDevelopment() : m.onMain()}
        </span>
        <FeatureArt kind={icon} />
        <h3 class={["mt-5 mb-2 text-xl font-semibold"]}>{title}</h3>
        <p class={["mb-5"]}>{body}</p>
        <p class={["mt-auto border-t border-hair pt-4 text-sm leading-relaxed"]}>{detail}</p>
      </article>
    {/each}
  </div>
  <Note>
    <a href={localizeHref("/docs/desk/")}>{m.deskGuide()} →</a> ·
    <a href={localizeHref("/changelog/")}>{m.changelog()}</a>
  </Note>
</Section>

<Section id="screens" title={m.screensTitle()}>
  <div class={["mb-6 grid items-center gap-4 lg:grid-cols-2"]}>
    <div>
      <h3 class={["font-display text-3xl font-semibold break-keep"]}>{m.screensIntro()}</h3>
      <p class={["my-4 text-muted"]}>{m.sample()}</p>
      <a class={["cmd cmd-line"]} href="/draft/" rel="external" hreflang="ko">{m.tryControls()} <Icon name="arrow" /></a>
    </div>
    <DeskLine staticWidth={524} />
  </div>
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
    <a href={localizeHref("/concept/")}>{m.reading()}</a> ·
    <a href="https://github.com/bunny-holes/burrow/blob/main/design/UI.md#porting-the-draft">{data.uiTitle}</a>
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
  <Note>{m.stopSharing()}</Note>
</Section>

<Section id="download" title={m.download()}>
  <Panel marks class="flex flex-wrap items-center justify-between gap-5 p-6">
    <p class="max-w-[62ch]">{m.versions()}</p>
    <a class="cmd cmd-primary" href={localizeHref("/download/")}>{m.getBuild()} <Icon name="arrow" /></a>
  </Panel>
</Section>
<Section id="read" title={m.resources()}>
  <nav class="flex flex-wrap gap-3" aria-label={m.resourcesNav()}>
    <a class="cmd cmd-line" href={localizeHref("/docs/")}>{m.documentation()}</a>
    <a class="cmd cmd-line" href={localizeHref("/changelog/")}>{m.changelog()}</a>
    <a class="cmd cmd-line" href="/draft/" rel="external" hreflang="ko">{m.draftLink()}</a>
  </nav>
</Section>
