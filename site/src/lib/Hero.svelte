<!-- Adapted from bunny-holes/saseon, site/src/lib/Hero.svelte (MIT). -->
<script lang="ts">
  import Logo from "./Logo.svelte";
  let { version, name, tagline, concept }: {
    version: string;
    name: string;
    tagline: string[];
    concept: string;
  } = $props();
</script>

<header class="grid items-center gap-10 lg:grid-cols-[minmax(0,1fr)_minmax(0,410px)]">
  <div>
    <p class="micro flex items-center gap-3"><Logo /> Bunny Holes / {version} / 개발 중</p>
    <h1 class="mt-5 font-display text-[clamp(44px,10vw,104px)] leading-none font-semibold tracking-[0.02em]">
      <span class="inline-block bg-accent pt-3.5 pr-8 pb-2.5 pl-5 text-onaccent cut-br-24">{name}</span>
    </h1>
    <p lang="en" class="micro mt-4.5 flex flex-wrap items-center gap-2 text-ink">
      {tagline[0]} <span class="h-px w-5 bg-ink"></span> {tagline[1]} <span class="h-1.5 w-10 bg-accent"></span> {tagline[2]}
    </p>
    <p class="mt-6 max-w-135 text-lg">같은 네트워크의 컴퓨터 여러 대를 키보드 하나와 마우스 하나로 씁니다. 화면 끝으로 마우스를 밀면 옆 컴퓨터에서 이어집니다.</p>
    <p class="mt-3 max-w-135 text-muted">
      주황 판은 ‘{concept}’를 가리킵니다. 어느 쪽에서든 직접 마우스나 키보드를 잡으면 그 컴퓨터가 조종합니다.
    </p>
    <nav class="mt-6 flex flex-wrap gap-2.5" aria-label="바로 가기">
      <a class="cmd cmd-primary" href="#use">설치와 사용법</a>
      <a class="cmd cmd-line" href="/draft/" rel="external">시안 보기 <span aria-hidden="true">→</span></a>
      <a class="cmd cmd-line" href="/docs/">Docs</a>
    </nav>
  </div>

  <figure class="relative mx-auto w-full max-w-105">
    <svg viewBox="0 0 410 246" class="w-full" aria-hidden="true">
      <g class="stroke-hair [stroke-dasharray:3_4]">
        <path d="M0 42H410 M0 122H410 M0 202H410 M94 0V246 M316 0V246" />
      </g>
      <path d="M6 42H161L182 63V202H6Z" class="fill-accent stroke-ink" />
      <path d="M228 42H383L404 63V202H228Z" class="fill-panel stroke-ink" />
      <path d="M182 122H228" class="stroke-accent stroke-2"/>
      <circle cx="94" cy="122" r="24" class="fill-none stroke-onaccent stroke-4" />
      <circle cx="94" cy="122" r="7" class="fill-onaccent" />
      <circle cx="316" cy="122" r="24" class="fill-none stroke-ink stroke-2" />
      <circle cx="316" cy="122" r="7" class="fill-accent" />
      <path d="M202 113L220 131L211 132L216 143L211 145L206 134L200 140Z" class="fill-ink stroke-ground stroke-2"/>
    </svg>
    <figcaption class="micro grid grid-cols-2 text-center"><span>이 컴퓨터</span><span>연결된 컴퓨터</span></figcaption>
  </figure>
</header>
