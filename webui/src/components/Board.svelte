<script lang="ts">
	import type { Hits } from '@/api/players';
	import {
		areas,
		heat,
		HEAT_GRADIENT,
		numberAt,
		ORDER,
		R,
	} from '@/lib/board';
	import { share } from '@/lib/format';

	type Props = {
		hits: Hits[];
		/** all darts, for the share of an area */
		darts: number;
	};

	const { hits, darts }: Props = $props();

	const list = $derived(areas(hits));
	const max = $derived(Math.max(1, ...list.map(a => a.hits)));
	// the square root, so the few hits next to the many still show
	const color = (n: number) =>
		n === 0 ? 'var(--card)' : heat(Math.sqrt(n / max));

	// a touch leaves right after the tap: the area stays until the next one
	let hovered = $state<number | null>(null);
	const info = $derived(hovered === null ? null : list[hovered]);
</script>

<figure class="board">
	<svg viewBox="-200 -200 400 400" role="img" aria-label="Hits on the board">
		<circle class="rim" r="198" />
		{#each list as a, i (i)}
			<path
				d={a.d}
				fill={color(a.hits)}
				fill-rule="evenodd"
				class:on={hovered === i}
				role="presentation"
				onpointerenter={() => (hovered = i)}
				onpointerdown={() => (hovered = i)}
				onpointerleave={e => {
					if (e.pointerType === 'mouse') hovered = null;
				}}
			>
				<title>{a.label}: {a.hits}×</title>
			</path>
		{/each}
		{#each ORDER as s, k (s)}
			{@const p = numberAt(k, 184)}
			<text x={p.x} y={p.y} dy="0.35em" text-anchor="middle">{s}</text>
		{/each}
		<circle class="wire" r={R.doubleOut} />
	</svg>

	<figcaption>
		<div class="info">
			{#if info}
				<b class="n">{info.label}</b>
				<span>
					{info.hits}× · {share(info.hits, darts)} of the darts
				</span>
			{:else}
				<span class="muted">Tap a field for its number</span>
			{/if}
		</div>
		<div class="legend">
			<span class="zero" title="never hit"></span>
			<span class="n">0</span>
			<span class="scale" style:background={HEAT_GRADIENT}></span>
			<span class="n">{max}×</span>
		</div>
		<p class="note muted">
			Inner and outer singles count together, so both have the same
			colour.
		</p>
	</figcaption>
</figure>

<style lang="scss">
	.board {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.9rem;
	}

	svg {
		width: 100%;
		max-width: 26rem;
		display: block;
	}

	.rim {
		fill: var(--ink);
	}

	path {
		stroke: var(--ink);
		stroke-width: 0.8;
		cursor: pointer;

		&.on {
			stroke: var(--yellow);
			stroke-width: 3;
		}
	}

	.wire {
		fill: none;
		stroke: var(--ink);
		stroke-width: 1.5;
		pointer-events: none;
	}

	text {
		fill: var(--card);
		font-family: 'Luckiest Guy', sans-serif;
		font-size: 16px;
		pointer-events: none;
	}

	figcaption {
		width: 100%;
		max-width: 26rem;
		display: flex;
		flex-direction: column;
		gap: 0.6rem;
	}

	.info {
		display: flex;
		align-items: baseline;
		justify-content: center;
		gap: 0.6rem;
		min-height: 1.9rem;

		b {
			font-size: 1.6rem;
			line-height: 1;
		}
	}

	.legend {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		font-size: 0.95rem;
	}

	.zero {
		width: 1rem;
		height: 1rem;
		border-radius: 0.3rem;
		background-color: var(--card);
		border: 2px solid var(--ink);
	}

	.scale {
		flex: 1;
		height: 0.8rem;
		border-radius: 999px;
		border: 2px solid var(--ink);
	}

	.note {
		font-size: 0.8rem;
		text-align: center;
	}
</style>
