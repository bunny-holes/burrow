<script lang="ts">
  import Section from "./Section.svelte";
  import Step from "./Step.svelte";
  import Code from "./Code.svelte";
</script>

<Section id="use" title="설치와 쓰는 법 / use">
  <ol class="grid gap-9 [&_a]:link">
    <Step number="01" label="안정판" title="1.x 설치">
      {#snippet text()}안정판은 <code>main</code>의 1.x입니다. 아래의 짝 맺기와 화면 설명은 개발 중인 2.0 기준입니다.{/snippet}
      <p><a href="https://github.com/bunny-holes/burrow/releases/latest">GitHub에서 안정판 받기 →</a></p>
    </Step>
    <Step number="02" label="개발판" title="2.0 빌드">
      {#snippet text()}두 컴퓨터에서 같은 <code>next</code> 커밋을 빌드합니다. 1.x와는 연결되지 않습니다.{/snippet}
      <Code file="next / Rust" code="cargo run --locked -p burrow" />
    </Step>
    <Step number="03" label="짝 맺기" title="선반에서 책상으로">
      {#snippet text()}선반에서 옆 컴퓨터의 위쪽 화살표를 누르고 실제 위치에 맞는 빈칸을 고릅니다.{/snippet}
      <p>카드에 뜬 여섯 자리를 옆 컴퓨터에 입력하세요. 두 컴퓨터가 연결되면 맞닿은 가장자리로 마우스를 옮겨 보세요. <a href="/docs/pairing/">Pairing guide →</a></p>
    </Step>
  </ol>
</Section>
