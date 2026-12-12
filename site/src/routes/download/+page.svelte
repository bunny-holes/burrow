<script lang="ts">
  import { Ring } from "#lib/draft.js";
  import Panel from "#lib/Panel.svelte";
  import Section from "#lib/Section.svelte";
  import type { PageProps } from "./$types";
  let { data }: PageProps = $props();
</script>

<svelte:head>
  <title>Download Burrow · Stable and preview</title>
  <meta name="description" content="Get the latest stable Burrow packages for macOS, Windows and Ubuntu, check a download or build Burrow 2.0." />
</svelte:head>

<header>
  <p class="micro">Burrow / GitHub Releases</p>
  <h1 class="mt-3 font-display text-5xl font-semibold">Download Burrow</h1>
  <p class="mt-4 max-w-[65ch] text-lg">Choose 1.x for a stable install. The desk and pairing screens on this site show 2.0.
    Keep both computers on the same version. The two generations cannot connect.</p>
</header>

{#each ["stable", "preview"] as const as key (key)}
  {@const release = data[key]}
  <Section id={key} title={key === "stable" ? "Stable 1.x · Latest" : "2.0 preview · Pre-release"}>
    <Panel marks class="p-5 sm:p-7">
      <div class="flex flex-wrap items-center gap-3">
        <Ring kind={release ? "live" : "empty"} size={26} />
        <h3 class="font-display text-2xl font-semibold">{release?.tagName ?? "No preview yet"}</h3>
        {#if release}<time class="micro ml-auto" datetime={release.date}>{release.date} UTC</time>{/if}
      </div>
      {#if release}
        {#each release.groups as group (group.platform)}
          <div class="mt-5 grid gap-3 border-t border-hair pt-5 md:grid-cols-[8rem_1fr]">
            <h4 class="font-display text-lg font-semibold">{group.platform}</h4>
            <div class="grid gap-4">
              {#each group.items as item (item.name)}
                <div class="grid gap-1 lg:grid-cols-[minmax(0,1.4fr)_1fr] lg:gap-6">
                  <div>
                    <a class="link font-mono text-sm wrap-anywhere" data-asset href={item.url}>{item.name}</a>
                    <p class="mt-1 font-mono text-xs text-muted">{item.bytes} bytes</p>
                  </div>
                  <p class="text-muted">{item.open}</p>
                </div>
              {:else}
                <p>No package yet. {#if key === "preview"}<a class="link" href="#source">Build from source</a>.{:else}Use the matching 1.x source tag, <code>{release.tagName}</code>.{/if}</p>
              {/each}
            </div>
          </div>
        {/each}
      {:else}
        <p class="mt-3 max-w-[64ch]">There are no 2.0 downloads for macOS, Windows or Linux yet.
          <a class="link" href="#source">Build from source</a> to try the new desk.</p>
      {/if}
    </Panel>
  </Section>
{/each}

<Section id="open" title="Before opening a download">
  <div class="grid gap-6 md:grid-cols-2">
    {#if data.stable.sums || data.preview?.sums}
      <Panel class="p-6">
        <h3 class="font-display text-xl font-semibold">Check the file</h3>
        <p class="my-3">Download <code>sums.txt</code> from the same release. Replace <code>FILE</code> with the downloaded filename. Compare the result with the SHA-256 value beside that name. Stop if they differ.</p>
        <dl class="grid gap-2 text-sm">
          {#each [["macOS","shasum -a 256 FILE"],["PowerShell","Get-FileHash FILE -Algorithm SHA256"],["Ubuntu","sha256sum FILE"]] as [os,cmd] (os)}
            <div class="flex flex-wrap justify-between gap-1 border-t border-faint pt-2"><dt>{os}</dt><dd><code>{cmd}</code></dd></div>
          {/each}
        </dl>
      </Panel>
    {/if}
    <Panel class="p-6">
      <h3 class="font-display text-xl font-semibold">First launch on macOS</h3>
      <p class="mt-3">Burrow has no Developer ID signature or Apple notarization. If macOS cannot verify the developer, try opening Burrow once. Only if you trust the source and have verified the file, choose <strong>Open Anyway</strong> in System Settings → Privacy &amp; Security and confirm.</p>
      <p class="mt-3"><a class="link" href="/docs/install/">Installation guide</a></p>
    </Panel>
  </div>
</Section>
<Section id="source" title="Build 2.0 from source">
  <Panel class="p-6">
    <p>With rustup installed, check out the same revision of <code>next</code> on both computers. Run this from the repository root.</p>
    <p class="my-4 border-l border-accent bg-panel2 p-4"><code>cargo run --locked -p burrow</code></p>
    <p>On macOS, use <code>scripts/bundle-macos.sh</code> for notifications. Linux still lacks input and clipboard sharing.
      See <a class="link" href="/docs/build/">platform requirements and build steps</a>.</p>
  </Panel>
</Section>
