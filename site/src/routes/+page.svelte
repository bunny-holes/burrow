<script lang="ts">
  import Hero from "#lib/Hero.svelte";
  import Section from "#lib/Section.svelte";
  import Note from "#lib/Note.svelte";
  import Panel from "#lib/Panel.svelte";
  import Use from "#lib/Use.svelte";
  import type { PageProps } from "./$types";

  let { data }: PageProps = $props();
  const platforms = [
    ["macOS", "Share a keyboard, mouse and clipboard text. Allow Accessibility and Input Monitoring when prompted."],
    ["Windows", "Keyboard, mouse and text clipboard sharing are implemented. Testing on two computers is still pending."],
    ["Linux", "The GPUI window targets X11 and Wayland. Input and clipboard sharing are still unavailable."],
  ];
  const features = [
    [
      "01",
      "Find nearby computers",
      "Computers on the same network appear on the shelf. Place one on your desk and the other computer mirrors the arrangement.",
      "pairing",
    ],
    [
      "02",
      "Switch screens",
      "If you cross to the screen on the right, move back through its left edge to return. Use that computer's own mouse or keyboard to take control there.",
      "desk",
    ],
    [
      "03",
      "Copy text",
      "Copied text goes to every paired computer that's connected. To stop sharing, hold the power button for 0.8 seconds.",
      "clipboard",
    ],
  ];
</script>

<svelte:head>
  <title>Burrow · One keyboard, one mouse, one desk</title>
  <meta
    name="description"
    content="Share a keyboard and mouse across computers on the same network. Learn how to install Burrow, pair computers and switch screens in Burrow 2.0."
  />
</svelte:head>

<Hero version={data.version} name={data.name} tagline={data.tagline} />
<Section id="features" title="What Burrow does">
  <div class="grid gap-4 md:grid-cols-3">
    {#each features as [number, title, body, slug] (slug)}
      <Panel as="article" marks class="p-6">
        <p class="micro flex items-center gap-2"><span class="h-1.5 w-7 bg-accent"></span>{number}</p>
        <h3 class="my-3 text-xl font-semibold"><a class="link" href={`/docs/${slug}/`}>{title}</a></h3>
        <p class="text-muted">{body}</p>
      </Panel>
    {/each}
  </div>
</Section>

<Section id="platforms" title="Platforms">
  <Panel class="divide-y divide-faint px-6">
    {#each platforms as [name, body] (name)}
      <div class="grid items-baseline gap-2 py-4 sm:grid-cols-[10rem_1fr]">
        <h3 class="font-display text-xl font-semibold">{name}</h3><p class="text-muted">{body}</p>
      </div>
    {/each}
  </Panel>
  <Note>
    These features describe the Rust app in development. We'll test them on two real computers before the first preview.
  </Note>
</Section>

<Section id="principles" title="Interface principles and notes">
  <div class="grid gap-4 md:grid-cols-3">
    {#each data.notes as note (note.title)}
      <Panel as="article" marks class="p-6">
        <h3 class="mb-2 text-lg font-semibold">{note.title}</h3>
        <p class="text-[15px] text-muted">{note.body}</p>
      </Panel>
    {/each}
  </div>
  <Note>
    These principles come from the interface draft. Read
    <a href="https://github.com/bunny-holes/burrow/blob/next/design/UI.md#porting-the-draft">{data.uiTitle}</a>
    to see how we apply them in GPUI.
  </Note>
</Section>

<Use />
<Section id="read" title="More resources">
  <nav class="flex flex-wrap gap-3" aria-label="Resources">
    <a class="cmd cmd-line" href="/docs/">Documentation</a>
    <a class="cmd cmd-line" href="/changelog/">Changelog</a>
    <a class="cmd cmd-line" href="/draft/" rel="external" hreflang="ko">Interface draft (Korean)</a>
  </nav>
  <Note>The interactive draft uses sample computers. It never connects to real ones.</Note>
</Section>
