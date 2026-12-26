<script lang="ts">
  let { kind }: { kind: "nearby" | "cursor" | "clipboard" | "place" | "server" | "vnc" } = $props();
</script>

<svg viewBox="0 0 240 108" aria-hidden="true" data-feature={kind}
  class={["mx-auto w-full max-w-64"]} fill="none" stroke="currentColor"
  stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
  {#if kind === "nearby"}
    {#each [24, 144] as x (x)}
      <rect {x} y="24" width="72" height="56" rx="12" class={["fill-panel2"]}/>
      <path d={`M${x+24} 88h24`} />
      <circle cx={x+36} cy="52" r="16" class={["fill-accent stroke-none"]} />
      <path d={`M${x+29} 52l5 5 10-11`} class={["stroke-onaccent"]} stroke-width="3.5"/>
    {/each}
    <path class={["flow stroke-accent-text"]} d="M101 52h38" stroke-dasharray="2 9" stroke-width="4"/>
  {:else if kind === "cursor"}
    <rect x="20" y="30" width="92" height="56" rx="9" />
    <rect x="128" y="16" width="92" height="65" rx="9" />
    <path d="M12 92h108m43-3h22m-11-8v8"/>
    <path class={["flow stroke-accent-text"]} d="M58 62Q110 5 176 48" stroke-dasharray="3 8" stroke-width="3"/>
    <path class={["pointer fill-accent stroke-onaccent"]} d="M163 39l7 36 9-10 9 16 8-5-10-16 14-2Z"/>
  {:else if kind === "clipboard"}
    <rect x="30" y="24" width="64" height="68" rx="9"/>
    <rect x="47" y="16" width="30" height="16" rx="6" class={["fill-panel"]}/>
    <path d="M46 47h32M46 57h32M46 67h17"/>
    <path d="M106 55h27m-9-9 9 9-9 9" class={["stroke-accent-text"]} stroke-width="4"/>
    <g class={["paste"]}>
      <rect x="146" y="22" width="64" height="66" rx="9" class={["fill-accent stroke-onaccent"]}/>
      <circle cx="167" cy="41" r="6" class={["fill-panel stroke-onaccent"]}/>
      <path d="M146 73l18-17 11 10 15-19 20 23" class={["stroke-onaccent"]}/>
    </g>
  {:else if kind === "place"}
    <path d="M24 51l30-25 30 25m-52-6v37h44V45M49 82V61h11v21M158 82V22h45v60m-54 0h64m-43-46h5m11 0h5m-21 13h5m11 0h5m-21 13h5m11 0h5"/>
    <path class={["flow stroke-accent"]} d="M90 54h60" stroke-dasharray="3 8"/>
    <path d="M120 72Q85 31 120 28Q155 31 120 72Z" class={["fill-accent stroke-none"]}/>
    <circle cx="120" cy="44" r="6" class={["fill-onaccent stroke-none"]}/>
  {:else if kind === "vnc"}
    <rect x="21" y="20" width="78" height="58" rx="9"/>
    <rect x="141" y="20" width="78" height="58" rx="9"/>
    <path d="M60 78v10m-18 0h36m102-10v10m-18 0h36"/>
    <path class={["flow stroke-accent"]} d="M78 52h84" stroke-dasharray="3 8" stroke-width="4"/>
    {#each [41, 161] as x (x)}
      <path transform={`translate(${x} 35)`} class={["fill-accent stroke-onaccent"]} d="M0 0l5 30 7-8 7 12 6-4-7-12 12-2Z"/>
    {/each}
  {:else}
    <rect x="50" y="16" width="112" height="68" rx="10"/>
    <path d="M88 93h36m-18-9v9M51 35h111M62 26h2m7 0h2"/>
    <g class={["paste"]}>
      <rect x="113" y="43" width="82" height="55" rx="8" class={["fill-accent stroke-onaccent"]}/>
      <path d="M139 55h30v30h-30zM154 55v30m-15-15h30" class={["stroke-onaccent"]}/>
    </g>
  {/if}
</svg>

<style>
  @media (prefers-reduced-motion: no-preference) {
    :global(article:is(:hover, :focus-within)) .flow {
      animation: connect 850ms linear;
    }
    :global(article:is(:hover, :focus-within)) .pointer {
      animation: glide 850ms ease-in-out;
    }
    :global(article:is(:hover, :focus-within)) .paste {
      animation: appear 600ms ease-out;
    }
  }
  @keyframes connect {
    to { stroke-dashoffset: -44; }
  }
  @keyframes glide {
    0% { transform: translate(-100px, 17px); }
    50% { transform: translate(-50px, -12px); }
  }
  @keyframes appear {
    from { opacity: 0; transform: translate(-24px, 5px); }
  }
</style>
