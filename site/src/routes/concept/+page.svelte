<script lang="ts">
  import { Ring } from "#lib/draft.js";
  import Section from "#lib/Section.svelte";
  import Panel from "#lib/Panel.svelte";
  import Logo from "#lib/Logo.svelte";
  import Example from "./Example.svelte";
  import type { PageProps } from "./$types";
  let { data }: PageProps = $props();
  const rings = [["this","This computer"],["live","Connected"],["offline","Offline"],["new","New"],["empty","Empty"]] as const;
</script>

<svelte:head>
  <title>Interface concept · Burrow</title>
  <meta name="description" content="Read the Burrow draft through its rings, plates, symbols and colours. See the rules for pairing, control and notices." />
</svelte:head>

<header class="flex flex-wrap items-end justify-between gap-6">
  <div>
    <p class="micro">Burrow / Interface concept</p>
    <h1 class="mt-3 font-display text-5xl font-semibold">{data.intro.title}</h1>
    <div class="mt-4 max-w-[60ch] text-lg">{@html data.intro.html}</div>
  </div>
  <a class="cmd cmd-primary" href="/draft/" rel="external" hreflang="ko">Try the draft (Korean) →</a>
</header>

{#each data.articles as article (article.title)}
  <Section id={article.title.toLowerCase().replaceAll(" ","-")} title={article.title}>
    {#if "notes" in article}
      <div class="grid gap-5 md:grid-cols-2">
        {#each article.notes as note (note.number)}
          <Panel marks as="article" class="flex flex-col gap-4 p-6">
            <div class="flex items-center gap-3">
              <span class="h-[5px] w-7 bg-accent"></span><span class="micro">N-{note.number}</span>
              <h3 class="text-lg font-semibold">{note.title}</h3>
            </div>
            <div class="grow text-muted">{@html note.html}</div>
            <Example title={note.title} />
          </Panel>
        {/each}
      </div>
    {:else}
      <Panel marks class="p-6 sm:p-8">
        <div class="max-w-[74ch] space-y-3 [&_a]:link">{@html article.html}</div>
        {#if article.title === "State grammar"}
          <ul class="mt-6 flex flex-wrap gap-6 border-t border-faint pt-5">
            {#each rings as [kind,label] (kind)}
              <li class="flex items-center gap-2"><Ring {kind} size={28}/>{label}</li>
            {/each}
          </ul>
        {:else if article.title === "Colour"}
          <div class="mt-6 overflow-x-auto font-mono text-xs">
            <table class="w-full text-left">
              <caption class="micro mb-4 text-left">saseon / role and contrast shade</caption>
              <tbody>
                {#each data.ramps as {role,cells} (role)}
                  <tr>
                    <th class="py-3 pr-4 font-medium" scope="row">{role}</th>
                    {#each cells as cell (cell.shade)}
                      <td class="p-2 text-center" style:background-color={"var(--color-" + cell.background + ")"} style:color={"var(--color-" + cell.foreground + ")"}>{cell.shade}</td>
                    {/each}
                  </tr>
                {/each}
              </tbody>
            </table>
            <table class="mt-8 w-full text-left">
              <caption class="micro mb-3 text-left">Line tokens / light and dark pairs</caption>
              <thead><tr><th>Token</th><th>Light</th><th>Dark</th></tr></thead>
              <tbody>
                {#each data.pairs as pair (pair.name)}
                  <tr class="border-t border-faint">
                    <th scope="row" class="pr-5 font-medium">{pair.name}</th>
                    {#each pair.keys as key, i (i)}
                      <td class="py-2 pr-4">
                        <span class="flex items-center gap-3 whitespace-nowrap"><span class="size-6 shrink-0 border border-hair" style:background-color={"var(--color-" + key + ")"}></span>{key}</span>
                      </td>
                    {/each}
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else if article.title === "Type"}
          <div class="mt-5 flex flex-wrap items-baseline gap-6 border-t border-faint pt-5">
            <span class="font-display text-3xl font-semibold">BURROW</span>
            <span class="text-xl">Share the clipboard</span>
            <span class="micro">Auto · 24800–24809</span>
          </div>
        {:else if article.title === "Logo"}
          <div class="mt-5 flex items-end gap-5"><Logo size={80}/><Logo size={32}/></div>
        {/if}
      </Panel>
    {/if}
  </Section>
{/each}
