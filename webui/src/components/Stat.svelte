<script lang="ts">
	type Props = {
		label: string;
		value: string | number;
		/** small text below the number */
		sub?: string;
		/** the green halftone tile with the yellow number, for the main one */
		lead?: boolean;
	};

	const { label, value, sub, lead = false }: Props = $props();
</script>

<div class="stat" class:lead>
	<span class="eyebrow">{label}</span>
	<!-- several numbers in one (180 · 140+ · 100+) are smaller, on one line -->
	<b class="n" class:long={String(value).length > 7}>{value}</b>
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
		border-radius: var(--radius);
		background-color: var(--card);
		border: var(--outline);
		box-shadow: var(--shadow);
		min-width: 0;
	}

	b {
		font-size: 2.4rem;
		line-height: 1;
		padding-top: 0.15em;
		white-space: nowrap;

		&.long {
			font-size: 1.7rem;
		}
	}

	small {
		font-size: 0.8rem;
		color: var(--ink-soft);
	}

	.lead {
		background: var(--dots), var(--green);
		color: var(--on-green);

		.eyebrow,
		small {
			color: var(--on-green-soft);
		}

		b {
			color: var(--yellow);
			-webkit-text-stroke: 4px var(--ink);
			paint-order: stroke fill;
			text-shadow: 3px 3px 0 var(--ink);
		}
	}
</style>
