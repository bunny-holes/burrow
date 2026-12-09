<script lang="ts" generics="K extends string">
	import type { HTMLAttributes } from 'svelte/elements';

	interface Props extends HTMLAttributes<HTMLSpanElement> {
		value: K;
		/** Every text the place can show. All of them take space, so switching never resizes it. */
		options: Record<K, string>;
	}

	let { value, options, class: cls = '', ...rest }: Props = $props();
</script>

<span class="inline-grid {cls}" {...rest}>
	{#each Object.entries(options) as [k, text] (k)}
		<span class="col-start-1 row-start-1 {k === value ? '' : 'invisible'}" aria-hidden={k !== value}>{text}</span>
	{/each}
</span>
