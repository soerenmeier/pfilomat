<script lang="ts">
	import { avg, formatDate, formatShortDate } from '@/lib/format';

	type Props = {
		/** [when the server got the match in ms, average], oldest first */
		points: [number, number][];
		/** the overall average, drawn as a line */
		overall: number;
	};

	const { points, overall }: Props = $props();

	let width = $state(600);
	const height = 220;
	const pad = { top: 16, right: 56, bottom: 28, left: 36 };

	const innerW = $derived(Math.max(10, width - pad.left - pad.right));
	const innerH = height - pad.top - pad.bottom;

	/** the y range in steps of 10, with some room */
	const yRange = $derived.by(() => {
		const values = points.map(p => p[1]).concat(overall);
		const lo = Math.max(0, Math.floor((Math.min(...values) - 2) / 10) * 10);
		const hi = Math.ceil((Math.max(...values) + 2) / 10) * 10;
		return [lo, Math.max(hi, lo + 10)];
	});

	const yTicks = $derived.by(() => {
		const [lo, hi] = yRange;
		const step = hi - lo > 60 ? 20 : 10;
		const ticks = [];
		for (let v = lo; v <= hi; v += step) ticks.push(v);
		return ticks;
	});

	// evenly spaced by match: many matches on one evening would bunch up
	// on a time axis
	const x = (i: number) =>
		pad.left +
		(points.length > 1 ? (i / (points.length - 1)) * innerW : innerW / 2);
	const y = (v: number) =>
		pad.top + innerH - ((v - yRange[0]) / (yRange[1] - yRange[0])) * innerH;

	const path = $derived(
		points
			.map(
				(p, i) =>
					`${i ? 'L' : 'M'}${x(i).toFixed(1)},${y(p[1]).toFixed(1)}`,
			)
			.join(''),
	);

	/** about five dates along the bottom */
	const xTicks = $derived.by(() => {
		const n = points.length;
		if (n === 0) return [];
		const want = Math.max(2, Math.min(6, Math.floor(innerW / 90)));
		const idx: number[] = [];
		for (let k = 0; k < want; k++) {
			const i = Math.round((k / (want - 1)) * (n - 1));
			if (!idx.includes(i)) idx.push(i);
		}
		return idx;
	});

	let hover = $state<number | null>(null);

	function onpointermove(e: PointerEvent) {
		const svg = e.currentTarget as SVGSVGElement;
		const rect = svg.getBoundingClientRect();
		const px = e.clientX - rect.left;
		if (points.length < 2) {
			hover = 0;
			return;
		}
		const i = Math.round(((px - pad.left) / innerW) * (points.length - 1));
		hover = Math.max(0, Math.min(points.length - 1, i));
	}
</script>

<div class="chart" bind:clientWidth={width}>
	<svg
		{width}
		{height}
		viewBox="0 0 {width} {height}"
		role="img"
		aria-label="Average per match"
		{onpointermove}
		onpointerleave={() => (hover = null)}
	>
		{#each yTicks as t (t)}
			<line
				class="grid"
				x1={pad.left}
				x2={width - pad.right}
				y1={y(t)}
				y2={y(t)}
			/>
			<text
				class="axis"
				x={pad.left - 8}
				y={y(t)}
				dy="0.32em"
				text-anchor="end"
			>
				{t}
			</text>
		{/each}

		{#each xTicks as i (i)}
			<text
				class="axis"
				x={x(i)}
				y={height - 8}
				text-anchor={i === 0
					? 'start'
					: i === points.length - 1
						? 'end'
						: 'middle'}
			>
				{formatShortDate(points[i][0])}
			</text>
		{/each}

		<line
			class="overall"
			x1={pad.left}
			x2={width - pad.right}
			y1={y(overall)}
			y2={y(overall)}
		/>
		<text
			class="overall-label"
			x={width - pad.right + 6}
			y={y(overall)}
			dy="0.32em"
		>
			Ø {avg(overall)}
		</text>

		<path class="line" d={path} />
		{#each points as p, i (i)}
			<circle
				class="dot"
				cx={x(i)}
				cy={y(p[1])}
				r={points.length > 40 ? 2.5 : 4}
			/>
		{/each}

		{#if hover !== null && points[hover]}
			<line
				class="cross"
				x1={x(hover)}
				x2={x(hover)}
				y1={pad.top}
				y2={pad.top + innerH}
			/>
			<circle
				class="dot-on"
				cx={x(hover)}
				cy={y(points[hover][1])}
				r="6"
			/>
		{/if}
	</svg>

	{#if hover !== null && points[hover]}
		<div
			class="tip"
			style:left="{Math.min(Math.max(x(hover), 70), width - 70)}px"
			style:top="{y(points[hover][1])}px"
		>
			<b class="n">{avg(points[hover][1])}</b>
			<span>{formatDate(points[hover][0])}</span>
		</div>
	{/if}
</div>

<style lang="scss">
	.chart {
		position: relative;
		width: 100%;
	}

	svg {
		display: block;
		touch-action: pan-y;
	}

	.grid {
		stroke: var(--line);
		stroke-width: 1;
	}

	.axis {
		font-size: 11px;
		font-weight: 600;
		fill: var(--ink-soft);
	}

	.overall {
		stroke: var(--orange);
		stroke-width: 2.5;
		stroke-dasharray: 6 4;
	}

	.overall-label {
		font-size: 12px;
		font-weight: 800;
		fill: var(--ink);
	}

	.line {
		fill: none;
		stroke: var(--green);
		stroke-width: 3;
		stroke-linejoin: round;
		stroke-linecap: round;
	}

	.dot {
		fill: var(--ink);
		stroke: var(--card);
		stroke-width: 2;
	}

	.cross {
		stroke: var(--ink-faint);
		stroke-width: 1;
	}

	.dot-on {
		fill: var(--yellow);
		stroke: var(--ink);
		stroke-width: 2;
	}

	.tip {
		position: absolute;
		transform: translate(-50%, calc(-100% - 14px));
		display: flex;
		flex-direction: column;
		align-items: center;
		padding: 0.35rem 0.7rem;
		border-radius: 0.8rem;
		background-color: var(--card);
		border: var(--outline);
		box-shadow: var(--shadow-small);
		color: var(--ink);
		font-size: 0.75rem;
		white-space: nowrap;
		pointer-events: none;

		b {
			font-size: 1.4rem;
			line-height: 1;
			padding-top: 0.15em;
		}
	}
</style>
