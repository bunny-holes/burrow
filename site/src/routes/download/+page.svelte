<script lang="ts">
  import { m } from "#lib/paraglide/messages.js";
  import { localizeHref } from "#lib/paraglide/runtime.js";
  import { Ring } from "#lib/draft.js";
  import Panel from "#lib/Panel.svelte";
  import Section from "#lib/Section.svelte";
  import type { PageProps } from "./$types";
  let { data }: PageProps = $props();
</script>

<svelte:head>
  <title>{m.downloadTitle()}</title>
  <meta name="description" content={m.downloadDescription()} />
</svelte:head>

<header>
  <p class="micro">{m.releaseSource()}</p>
  <h1 class="mt-3 font-display text-5xl font-semibold">{m.getBurrow()}</h1>
  <p class="mt-4 max-w-[65ch] text-lg">{m.chooseVersion()}</p>
</header>

{#each ["stable", "preview"] as const as key (key)}
  {@const release = data[key]}
  <Section id={key} title={key === "stable" ? m.stable() : m.preview()}>
    <Panel marks class="p-5 sm:p-7">
      <div class="flex flex-wrap items-center gap-3">
        <Ring kind={release ? "live" : "empty"} size={26} />
        <h3 class="font-display text-2xl font-semibold">{release?.tagName ?? m.unavailable()}</h3>
        {#if release}<time class="micro ml-auto" datetime={release.date}>{m.releaseTime({date:release.date})}</time>{/if}
      </div>
      {#if release}
        {#each release.groups as group (group.platform)}
          <div class="mt-5 grid gap-3 border-t border-hair pt-5 md:grid-cols-[8rem_1fr]">
            <h4 class="font-display text-lg font-semibold">{group.platform === "Checksums" ? m.checksums() : group.platform}</h4>
            <div class="grid gap-4">
              {#each group.items as item (item.name)}
                <div class="grid gap-1 lg:grid-cols-[minmax(0,1.4fr)_1fr] lg:gap-6">
                  <div>
                    <a class="link font-mono text-sm wrap-anywhere" data-asset href={item.url}>{item.name}</a>
                    <p class="mt-1 font-mono text-xs text-muted">{m.fileSize({bytes:item.bytes})}</p>
                  </div>
                  <p class="text-muted">{item.open}</p>
                </div>
              {:else}
                <p>{m.noPackage()} {#if key === "preview"}<a class="link" href="#source">{m.buildSource()}</a>.{:else}{m.stableTag({tag:release.tagName})}{/if}</p>
              {/each}
            </div>
          </div>
        {/each}
      {:else}
        <p class="mt-3 max-w-[64ch]">{m.missingPreview()}
          <a class="link" href="#source">{m.buildSource()}</a></p>
      {/if}
    </Panel>
  </Section>
{/each}

<Section id="open" title={m.beforeOpening()}>
  <div class="grid gap-6 md:grid-cols-2">
    {#if data.stable.sums || data.preview?.sums}
      <Panel class="p-6">
        <h3 class="font-display text-xl font-semibold">{m.checkFile()}</h3>
        <p class="my-3">{m.verify()}</p>
        <dl class="grid gap-2 text-sm">
          {#each [["macOS","shasum -a 256 FILE"],["PowerShell","Get-FileHash FILE -Algorithm SHA256"],["Ubuntu","sha256sum FILE"]] as [os,cmd] (os)}
            <div class="flex flex-wrap justify-between gap-1 border-t border-faint pt-2"><dt>{os}</dt><dd><code>{cmd}</code></dd></div>
          {/each}
        </dl>
      </Panel>
    {/if}
    <Panel class="p-6">
      <h3 class="font-display text-xl font-semibold">{m.firstMac()}</h3>
      <p class="mt-3">{m.unsigned()}</p>
      <p class="mt-3"><a class="link" href={localizeHref("/docs/install/")}>{m.installGuide()}</a></p>
    </Panel>
  </div>
</Section>
<Section id="source" title={m.buildTwo()}>
  <Panel class="p-6">
    <p>{m.compile()}</p>
    <p class="my-4 border-l border-accent bg-panel2 p-4"><code>cargo run --locked -p burrow</code></p>
    <p>{m.sourceMac()} <a class="link" href={localizeHref("/docs/build/")}>{m.buildSteps()}</a></p>
  </Panel>
</Section>
