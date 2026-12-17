<script lang="ts" generics="T extends string | number">
	type Props = {
		options: { value: T; label: string }[];
		value: T;
		label: string;
		onchange: (value: T) => void;
	};

	const { options, value, label, onchange }: Props = $props();
</script>

<div class="toggle" role="group" aria-label={label}>
	{#each options as o (o.value)}
		<button
			type="button"
			class:on={o.value === value}
			aria-pressed={o.value === value}
			onclick={() => onchange(o.value)}
		>
			{o.label}
		</button>
	{/each}
</div>

<style lang="scss">
	.toggle {
		display: inline-flex;
		padding: 0.25rem;
		border-radius: 999px;
		background-color: var(--card);
		border: var(--outline);
		box-shadow: var(--shadow-small);
	}

	button {
		min-width: 3.6rem;
		padding: 0.45rem 1rem;
		border-radius: 999px;
		font-size: 0.95rem;
		font-weight: 800;
		color: var(--ink-soft);

		&.on {
			background-color: var(--yellow);
			color: var(--ink);
		}
	}
</style>
