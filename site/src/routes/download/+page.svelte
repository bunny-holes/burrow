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
  <p class={["mt-3 max-w-[65ch]"]}>{m.noInstaller()} {m.linuxFeatures()}</p>
</header>

<Section id="preview" title={m.preview()}>
  <Panel marks class="p-5 sm:p-7">
    <div class="flex flex-wrap items-center gap-3">
      <Ring kind={preview ? "live" : "empty"} size={26} />
      <h3 class="font-display text-2xl font-semibold">{preview?.tagName ?? m.unavailable()}</h3>
      {#if preview}<time class="micro ml-auto" datetime={preview.date}>{m.releaseTime({date:preview.date})}</time>{/if}
    </div>
    {#if preview}
      <p class={["mt-4"]}>{m.noBuild()}</p>
      {#if preview.tagName === "v2.0.0-next.1"}
        <p class={["mt-2"]}><a class={["link"]} href={localizeHref("/changelog/")}>{m.previewWarning()}</a></p>
      {/if}
      {#each preview.files as item (item.name)}
        <div class="mt-5 grid gap-3 border-t border-hair pt-5 md:grid-cols-[8rem_1fr]">
          <h4 class="font-display text-lg font-semibold">{item.label}</h4>
          <div class="grid gap-1 lg:grid-cols-[minmax(0,1.4fr)_1fr] lg:gap-6">
            <div>
              {#if item.url === preview.mac.url}
                <a class={["cmd cmd-primary"]} data-asset data-mac-download href={item.url}>{m.downloadMac()}</a>
                <p class={["mt-2 font-mono text-xs wrap-anywhere"]}>{item.name}</p>
              {:else}
                <a class={["link font-mono text-sm wrap-anywhere"]} data-asset href={item.url}>{item.name}</a>
              {/if}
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
    <div class="grid gap-6 md:grid-cols-2">
      <Panel class="p-6">
        <h3 class="font-display text-xl font-semibold">{m.checkFile()}</h3>
        <p class="my-3">{m.verify()}</p>
        <code class={["break-all"]}>shasum -a 256 {preview.mac.name}</code>
      </Panel>
      <Panel class="p-6">
        <h3 class="font-display text-xl font-semibold">{m.firstMac()}</h3>
        <p class="mt-3">{m.unsigned()}</p>
        <p class="mt-3">{m.permissionsAgain()}</p>
      </Panel>
    </div>
    <p class="mt-3"><a class="link" href={localizeHref("/docs/install/")}>{m.installGuide()}</a></p>
  </Section>
{/if}

<Section id="source" title={m.buildTwo()}>
  <Panel class="p-6">
    <p>{m.compile()}</p>
    <p class="my-4 border-l border-accent bg-panel2 p-4"><code>cargo xtask dev</code></p>
    <p>{m.sourceMac()}</p>
    <p class="mt-3"><a class="link" href={localizeHref("/docs/build/")}>{m.buildSteps()}</a></p>
  </Panel>
</Section>
