<!-- The draft mark, with the ears and hole in saseon tokens. -->
<script lang="ts">
  let { size = 32 }: { size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 32 32" aria-hidden="true">
  <path d="M.5 .5H25L31.5 7V31.5H.5Z" class="fill-accent stroke-ink" />
  <ellipse cx="16" cy="24" rx="10" ry="3.4" class="fill-surface-950" />
  <g class="stroke-onaccent" stroke-width="1">
    <ellipse cx="12" cy="14.5" rx="2.8" ry="8.3" transform="rotate(-12 12 14.5)" class="fill-surface-50" />
    <ellipse cx="20" cy="14.5" rx="2.8" ry="8.3" transform="rotate(12 20 14.5)" class="fill-surface-50" />
  </g>
  <ellipse cx="12" cy="14.5" rx="1.2" ry="5.8" transform="rotate(-12 12 14.5)" class="fill-primary-200" />
  <ellipse cx="20" cy="14.5" rx="1.2" ry="5.8" transform="rotate(12 20 14.5)" class="fill-primary-200" />
  <path d="M6 24a10 3.4 0 0 0 20 0" class="fill-surface-950" />
</svg>
