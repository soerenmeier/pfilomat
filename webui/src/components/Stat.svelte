<script lang="ts">
	type Props = {
		label: string;
		value: string | number;
		/** small text below the number */
		sub?: string;
		/** the dark tile with the yellow number, for the main one */
		lead?: boolean;
	};

	const { label, value, sub, lead = false }: Props = $props();
</script>

<div class="stat" class:lead>
	<span class="eyebrow">{label}</span>
	<b class="n">{value}</b>
	{#if sub}
		<small>{sub}</small>
	{/if}
</div>

<style lang="scss">
	.stat {
		display: flex;
		flex-direction: column;
		gap: 0.2rem;
		padding: 1rem 1.1rem 1.05rem;
		border-radius: 1.5rem;
		background-color: var(--card);
		box-shadow: inset 0 0 0 3px var(--line);
		min-width: 0;
	}

	b {
		font-size: 2.6rem;
		line-height: 1;
	}

	small {
		font-size: 0.8rem;
		color: var(--ink-soft);
	}

	.lead {
		background-color: var(--ink);
		box-shadow: none;
		color: var(--on-ink);

		.eyebrow,
		small {
			color: var(--on-ink-soft);
		}

		b {
			color: var(--yellow);
		}
	}
</style>
