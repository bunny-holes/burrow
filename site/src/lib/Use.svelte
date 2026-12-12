<script lang="ts">
  import Section from "./Section.svelte";
  import Step from "./Step.svelte";
  import Code from "./Code.svelte";
</script>

<Section id="use" title="Install and use Burrow">
  <ol class="grid gap-9 [&_a]:link">
    <Step number="01" label="Stable" title="Install Burrow 1.x">
      {#snippet text()}
        The stable release is 1.x on <code>main</code>. The pairing steps and screen descriptions below apply to
        the 2.0 development build.
      {/snippet}
      <p><a href="https://github.com/bunny-holes/burrow/releases/latest">Get the stable release on GitHub →</a></p>
    </Step>
    <Step number="02" label="Development" title="Build Burrow 2.0">
      {#snippet text()}
        Build the same commit from <code>next</code> on both computers. Burrow 2.0 cannot connect to 1.x.
      {/snippet}
      <Code file="next / Rust" code="cargo run --locked -p burrow" />
    </Step>
    <Step number="03" label="Pairing" title="From the shelf to the desk">
      {#snippet text()}
        On the shelf, click the up arrow on the other computer's card. Pick an empty cell that matches
        its position on your desk.
      {/snippet}
      <p>
        Read the six digits on the card and type them on the other computer. Once the computers connect, move
        the pointer across the shared edge. <a href="/docs/pairing/">Pairing guide →</a>
      </p>
    </Step>
  </ol>
</Section>
