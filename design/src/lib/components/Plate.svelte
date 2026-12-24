<script lang="ts">
	// A computer as a small screen: its system and a mark in the top corners, its name in the middle. The same plate
	// stands on the board, waits on the shelf and lies in the row of computers that do not answer.
	import type { Snippet } from 'svelte';
	import type { HTMLAttributes } from 'svelte/elements';
	import Icon from './Icon.svelte';
	import { osIcon } from '../os';

	interface Props extends HTMLAttributes<HTMLDivElement> {
		name: string;
		os: string;
		/** The classes of the line with the two marks. */
		top?: string;
		corner?: Snippet;
		children?: Snippet;
	}
	let { name, os, top = '', corner, children, class: cls = '', ...rest }: Props = $props();
</script>

<div class="flex h-full flex-col border cut-tr-11 {cls}" {...rest}>
	<div class="flex items-center justify-between px-2 pt-1.5 {top}">
		<Icon name={osIcon(os)} size={14} />
		{@render corner?.()}
	</div>
	<div class="grid flex-1 place-content-center px-1 pb-2 text-center">
		<div class="truncate font-display text-[17px] leading-tight font-semibold">{name}</div>
		{@render children?.()}
	</div>
</div>
