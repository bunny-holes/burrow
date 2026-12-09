<script lang="ts">
	// The name of an icon, shown on hover or keyboard focus of the nearest .group. It floats, so it never moves anything.
	let { text, at = 'bottom' }: { text: string; at?: 'bottom' | 'top' | 'right' | 'left' } = $props();
	const place = {
		bottom: 'top-[calc(100%+6px)] left-1/2 -translate-x-1/2',
		top: 'bottom-[calc(100%+6px)] left-1/2 -translate-x-1/2',
		right: 'left-[calc(100%+8px)] top-1/2 -translate-y-1/2',
		left: 'right-[calc(100%+8px)] top-1/2 -translate-y-1/2',
	};
</script>

<span
	class="pointer-events-none invisible absolute z-50 border border-plate bg-plate px-2 py-1 font-mono text-[11px] leading-none font-medium tracking-[.06em] whitespace-nowrap text-onplate opacity-0 transition-opacity delay-150 group-hover:visible group-hover:opacity-100 group-focus-visible:visible group-focus-visible:opacity-100 {place[at]}"
	aria-hidden="true">{text}</span
>
