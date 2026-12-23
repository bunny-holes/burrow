<script lang="ts">
  import { m } from "#lib/paraglide/messages.js";
  import { localizeHref } from "#lib/paraglide/runtime.js";
  import { Ring } from "#lib/draft.js";
  import Panel from "#lib/Panel.svelte";
  import Section from "#lib/Section.svelte";
  import type { PageProps } from "./$types";
  let { data }: PageProps = $props();
  const preview = $derived(data.preview);
</script>

<svelte:head>
  <title>{m.downloadTitle()}</title>
  <meta name="description" content={m.downloadDescription()} />
</svelte:head>

<header>
  <p class="micro">{m.releaseSource()}</p>
  <h1 class="mt-3 font-display text-5xl font-semibold">{m.getBurrow()}</h1>
  <p class="mt-4 max-w-[65ch] text-lg">{m.sameBuild()}</p>
  <p class="mt-3 max-w-[65ch]">{m.linuxFeatures()}</p>
</header>

<Section id="preview" title={m.preview()}>
  <Panel marks class="p-5 sm:p-7">
    <div class="flex flex-wrap items-center gap-3">
      <Ring kind={preview ? "live" : "empty"} size={26} />
      <h3 class="font-display text-2xl font-semibold">{preview?.tagName ?? m.unavailable()}</h3>
      {#if preview}<time class="micro ml-auto" datetime={preview.date}>{m.releaseTime({date:preview.date})}</time>{/if}
    </div>
    {#if preview}
      {#each preview.files as item (item.name)}
        <div class="mt-5 grid gap-3 border-t border-hair pt-5 md:grid-cols-[8rem_1fr]">
          <h4 class="font-display text-lg font-semibold">{item.label}</h4>
          <div class="grid gap-1 lg:grid-cols-[minmax(0,1.4fr)_1fr] lg:gap-6">
            <div>
              <a class="link font-mono text-sm wrap-anywhere" data-asset href={item.url}>{item.name}</a>
              <p class="mt-1 font-mono text-xs text-muted">{m.fileSize({bytes:item.bytes})}</p>
            </div>
            <p class="text-muted">{item.open}</p>
          </div>
        </div>
      {/each}
    {:else}
      <p class="mt-3"><a class="link" href="#source">{m.buildSource()}</a></p>
    {/if}
  </Panel>
</Section>

{#if preview}
  <Section id="open" title={m.beforeOpening()}>
    <Panel class="p-6">
      <h3 class="font-display text-xl font-semibold">{m.checkFile()}</h3>
      <p class="my-3">{m.verify()}</p>
      <p>{m.mac()} · <code>shasum -a 256 FILE</code></p>
      <p>{m.linux()} · <code>sha256sum FILE</code></p>
    </Panel>
    <div class="mt-6 grid gap-6 md:grid-cols-2">
      <Panel class="p-6">
        <h3 class="font-display text-xl font-semibold">{m.firstMac()}</h3>
        <p class="mt-3">{m.unsigned()}</p>
      </Panel>
      <Panel class="min-w-0 p-6">
        <h3 class="font-display text-xl font-semibold">{m.startLinux()}</h3>
        <p class="my-3">{m.unpackLinux()}</p>
        <code class="wrap-anywhere">tar -xzf {preview.linuxFolder}.tar.gz<br />cd {preview.linuxFolder}<br />./burrow</code>
      </Panel>
    </div>
    <p class="mt-3"><a class="link" href={localizeHref("/docs/install/")}>{m.installGuide()}</a></p>
  </Section>
{/if}

<Section id="source" title={m.buildTwo()}>
  <Panel class="p-6">
    <p>{m.compile()}</p>
    <p class="my-4 border-l border-accent bg-panel2 p-4"><code>cargo run --locked -p burrow</code></p>
    <p>{m.sourceMac()}</p>
    <p class="mt-3"><a class="link" href={localizeHref("/docs/build/")}>{m.buildSteps()}</a></p>
  </Panel>
</Section>
