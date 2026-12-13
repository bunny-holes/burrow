<script lang="ts">
  import { m } from "#lib/paraglide/messages.js";
  import { Ring } from "#lib/draft.js";
  import Section from "#lib/Section.svelte";
  import Panel from "#lib/Panel.svelte";
  import Logo from "#lib/Logo.svelte";
  import Example from "./Example.svelte";
  import type { PageProps } from "./$types";
  let { data }: PageProps = $props();
  const rings = [["this",m.thisComputer()],["live",m.connected()],["offline",m.offline()],["new",m.found()],["empty",m.empty()]] as const;
</script>

<svelte:head>
  <title>{m.conceptTitle()}</title>
  <meta name="description" content={m.conceptMeta()} />
</svelte:head>

<header class="flex flex-wrap items-end justify-between gap-6">
  <div>
    <p class="micro">{m.conceptLabel()}</p>
    <h1 class="mt-3 font-display text-5xl font-semibold">{data.intro.title}</h1>
    <div class="mt-4 max-w-[60ch] text-lg">{@html data.intro.html}</div>
  </div>
  <a class="cmd cmd-primary" href="/draft/" rel="external" hreflang="ko">{m.tryDraft()}</a>
</header>

{#each data.articles as article (article.title)}
  <Section id={article.id.toLowerCase().replaceAll(" ","-")} title={article.title}>
    {#if "notes" in article}
      <div class="grid gap-5 md:grid-cols-2">
        {#each article.notes as note (note.number)}
          <Panel marks as="article" class="flex flex-col gap-4 p-6">
            <div class="flex items-center gap-3">
              <span class="h-[5px] w-7 bg-accent"></span><span class="micro">N-{note.number}</span>
              <h3 class="text-lg font-semibold">{note.title}</h3>
            </div>
            <div class="grow text-muted">{@html note.html}</div>
            <Example title={note.id} />
          </Panel>
        {/each}
      </div>
    {:else}
      <Panel marks class="p-6 sm:p-8">
        <div class="max-w-[74ch] space-y-3 [&_a]:link">{@html article.html}</div>
        {#if article.id === "State grammar"}
          <ul class="mt-6 flex flex-wrap gap-6 border-t border-faint pt-5">
            {#each rings as [kind,label] (kind)}
              <li class="flex items-center gap-2"><Ring {kind} size={28}/>{label}</li>
            {/each}
          </ul>
        {:else if article.id === "Colour"}
          <div class="mt-6 overflow-x-auto font-mono text-xs">
            <table class="w-full text-left">
              <caption class="micro mb-4 text-left">{m.roles()}</caption>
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
              <caption class="micro mb-3 text-left">{m.pairs()}</caption>
              <thead><tr><th>{m.token()}</th><th>{m.light()}</th><th>{m.dark()}</th></tr></thead>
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
        {:else if article.id === "Type"}
          <div class="mt-5 flex flex-wrap items-baseline gap-6 border-t border-faint pt-5">
            <span class="font-display text-3xl font-semibold">BURROW</span>
            <span class="text-xl">{m.share()}</span>
            <span class="micro">{m.auto()} · 24800–24809</span>
          </div>
        {:else if article.id === "Logo"}
          <div class="mt-5 flex items-end gap-5"><Logo size={80}/><Logo size={32}/></div>
        {/if}
      </Panel>
    {/if}
  </Section>
{/each}
