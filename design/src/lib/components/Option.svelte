<script lang="ts">
	import Icon, { type IconName } from './Icon.svelte';
	import Toggle from './Toggle.svelte';

	let { checked = $bindable(false), title, icon, disabled = false }: { checked?: boolean; title: string; icon: IconName; disabled?: boolean } = $props();
</script>

<div class="flex items-center gap-3 {disabled ? 'opacity-55' : ''}">
	<Icon name={icon} size={20} class={checked ? 'text-ink' : 'text-muted'} />
	<span class="flex-1 text-[15px] leading-snug font-medium">{title}</span>
	<Toggle bind:checked label={title} {disabled} />
</div>
