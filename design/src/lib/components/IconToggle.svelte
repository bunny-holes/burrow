<script lang="ts">
	// An option as a symbol: a square that is dark when on. Its name is the tooltip and the accessible name.
	import Icon, { type IconName } from './Icon.svelte';
	import Tip from './Tip.svelte';

	let { checked = $bindable(false), icon, label, disabled = false, at = 'bottom' }: { checked?: boolean; icon: IconName; label: string; disabled?: boolean; at?: 'bottom' | 'top' | 'right' | 'left' } = $props();
</script>

<button
	type="button"
	role="switch"
	aria-checked={checked}
	aria-label={label}
	{disabled}
	onclick={() => (checked = !checked)}
	class="group relative grid size-11 shrink-0 cursor-pointer place-items-center border transition-colors disabled:cursor-default disabled:opacity-35 {checked ? 'border-plate bg-plate text-onplate hover:enabled:border-(--plate-hover) hover:enabled:bg-(--plate-hover)' : 'border-hair bg-panel text-muted hover:enabled:border-ink hover:enabled:bg-panel2 hover:enabled:text-ink'}"
>
	<Icon name={icon} size={20} />
	<span class="absolute top-[3px] right-[3px] size-[5px] bg-accent {checked ? '' : 'invisible'}"></span>
	<Tip text={label} {at} />
</button>
