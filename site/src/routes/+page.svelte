<script lang="ts">
  import Hero from "#lib/Hero.svelte";
  import Section from "#lib/Section.svelte";
  import Note from "#lib/Note.svelte";
  import Panel from "#lib/Panel.svelte";
  import Screen from "#lib/Screen.svelte";
  import { Icon } from "#lib/draft.js";
  import type { PageProps } from "./$types";

  let { data }: PageProps = $props();
  const screens = [
    ["paired", "On the desk", "The orange card is this computer. Follow the solid join to desk-pc on the right. The hatched thinkpad is offline."],
    ["alone", "First start", "This computer stands in the middle. The shelf below stays empty until Burrow finds a neighbour."],
    ["waiting", "Pairing", "Place air-13 from the shelf. Its card shows the six digits to type on that computer."],
  ] as const;
  const platforms = [
    ["macOS", "Share a keyboard, mouse and clipboard text. Allow Accessibility and Input Monitoring when prompted."],
    ["Windows", "Keyboard, mouse and text clipboard sharing are implemented. Testing on two computers is still pending."],
    ["Linux", "The GPUI window targets X11 and Wayland. Input and clipboard sharing are still unavailable."],
  ];
  const features = [
    [
      "nearby",
      "Find nearby computers",
      "Computers on the same network appear on the shelf. Place one on your desk and the other computer mirrors the arrangement.",
      "pairing",
    ],
    [
      "cursor",
      "Switch screens",
      "If you cross to the screen on the right, move back through its left edge to return. Use that computer's own mouse or keyboard to take control there.",
      "desk",
    ],
    [
      "clipboard",
      "Copy text",
      "Copied text goes to every paired computer that's connected. To stop sharing, hold the power button for 0.8 seconds.",
      "clipboard",
    ],
  ] as const;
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
    {#each features as [icon, title, body, slug] (slug)}
      <Panel as="article" marks class="p-6">
        <p class="micro flex items-center gap-2"><span class="h-1.5 w-7 bg-accent"></span><Icon name={icon} /></p>
        <h3 class="my-3 text-xl font-semibold"><a class="link" href={`/docs/${slug}/`}>{title}</a></h3>
        <p class="text-muted">{body}</p>
      </Panel>
    {/each}
  </div>
</Section>

<Section id="screens" title="The 2.0 desk">
  <p class="mb-5 max-w-[72ch]">Explore three still views of the draft with sample computers.
    <a class="link" href="/draft/" rel="external" hreflang="ko">Try the controls in the interactive draft</a>.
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
    The Rust build still shows a dash or a permissions warning for the computer in control.
    See <a href="/concept/">how to read the rings and plates</a> and
    <a href="https://github.com/bunny-holes/burrow/blob/next/design/UI.md#porting-the-draft">{data.uiTitle}</a>.
  </Note>
</Section>

<Section id="platforms" title="Platforms · 2.0 in development">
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

<Section id="download" title="Download">
  <Panel marks class="flex flex-wrap items-center justify-between gap-5 p-6">
    <p class="max-w-[62ch]">Choose 1.x for a stable install. The 2.0 build shown here uses a different protocol.
      Use the same version on both computers.</p>
    <a class="cmd cmd-primary" href="/download/">Downloads by platform <Icon name="arrow" /></a>
  </Panel>
</Section>
<Section id="read" title="More resources">
  <nav class="flex flex-wrap gap-3" aria-label="Resources">
    <a class="cmd cmd-line" href="/docs/">Documentation</a>
    <a class="cmd cmd-line" href="/changelog/">Changelog</a>
    <a class="cmd cmd-line" href="/draft/" rel="external" hreflang="ko">Interface draft (Korean)</a>
  </nav>
  <Note>The interactive draft uses sample computers. It never connects to real ones.</Note>
</Section>
