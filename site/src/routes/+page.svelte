<script lang="ts">
  import Hero from "#lib/Hero.svelte";
  import Section from "#lib/Section.svelte";
  import Note from "#lib/Note.svelte";
  import Panel from "#lib/Panel.svelte";
  import Use from "#lib/Use.svelte";
  import type { PageProps } from "./$types";

  let { data }: PageProps = $props();
  const platforms = [
    ["macOS", "키보드·마우스와 텍스트 공유. 손쉬운 사용과 입력 모니터링 권한이 필요합니다."],
    ["Windows", "키보드·마우스와 텍스트 공유. 두 컴퓨터에서의 실사용 검증이 남아 있습니다."],
    ["Linux", "GPUI 창은 X11과 Wayland를 대상으로 빌드합니다. 입력과 클립보드 공유는 아직 지원하지 않습니다."],
  ];
  const features = [
    ["01", "근처에서 찾기", "같은 네트워크에서 찾은 컴퓨터가 선반에 올라옵니다. 한쪽에서 자리를 정하면 반대편에는 거울처럼 놓입니다.", "pairing"],
    ["02", "화면 넘기기", "오른쪽 화면으로 넘어갔다면 왼쪽 끝으로 돌아오세요. 그 컴퓨터의 마우스나 키보드를 직접 쓰면 거기서 조종권을 되찾습니다.", "desk"],
    ["03", "텍스트 복사", "복사한 글은 짝을 맺고 연결된 모든 컴퓨터로 갑니다. 공유를 멈추려면 전원 버튼을 0.8초 동안 누르세요.", "clipboard"],
  ];
</script>

<svelte:head>
  <title>Burrow · 키보드 하나, 마우스 하나, 한 책상</title>
  <meta name="description" content="같은 네트워크에 있는 컴퓨터 여러 대에서 키보드와 마우스를 함께 씁니다. Burrow 2.0의 짝 맺기, 화면 넘기기, 설치 방법을 소개합니다." />
</svelte:head>

<Hero version={data.version} name={data.name} tagline={data.tagline} concept={data.concept} />
<Section id="features" title="하는 일 / on the desk">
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

<Section id="platforms" title="플랫폼 / platforms">
  <Panel class="divide-y divide-faint px-6">
    {#each platforms as [name, body] (name)}
      <div class="grid items-baseline gap-2 py-4 sm:grid-cols-[10rem_1fr]">
        <h3 class="font-display text-xl font-semibold">{name}</h3><p class="text-muted">{body}</p>
      </div>
    {/each}
  </Panel>
  <Note>위 표는 개발 중인 Rust 앱 기준입니다. 첫 미리보기 전에 실제 컴퓨터 두 대에서 동작을 확인합니다.</Note>
</Section>

<Section id="principles" title="원칙과 노트 / interface notes">
  <div class="grid gap-4 md:grid-cols-3">
    {#each data.notes as note (note.title)}
      <Panel as="article" marks class="p-6">
        <h3 class="mb-2 text-lg font-semibold">{note.title}</h3>
        <p class="text-[15px] text-muted">{note.body}</p>
      </Panel>
    {/each}
  </div>
  <Note>시안에서 가져온 화면 원칙입니다. <a href="https://github.com/bunny-holes/burrow/blob/next/design/UI.md#porting-the-draft">{data.uiTitle}</a>에서 GPUI로 옮기는 방법을 읽어 보세요.</Note>
</Section>

<Use />
<Section id="read" title="더 보기 / resources">
  <nav class="flex flex-wrap gap-3" aria-label="참고 자료">
    <a class="cmd cmd-line" href="/docs/">문서 · English</a>
    <a class="cmd cmd-line" href="/changelog/">변경 기록</a>
    <a class="cmd cmd-line" href="/draft/" rel="external">화면 초안 · 한국어</a>
  </nav>
  <Note>초안은 예시 컴퓨터로 동작을 보여 주는 대화형 페이지입니다. 실제 컴퓨터에 연결하지 않습니다.</Note>
</Section>
