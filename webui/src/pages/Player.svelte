<script module lang="ts">
	import { player } from '@/api/players';

	/** `start` is the query, ?start=501 shows only the 501 matches */
	export async function loadProps({
		key,
		start,
	}: {
		key: string;
		start?: string;
	}) {
		return {
			player: await player(decodeURIComponent(key)),
			start: Number(start) || 0,
		};
	}
</script>

<script lang="ts">
	import type { PlayerDetail } from '@/api/players';
	import AverageChart from '@/components/AverageChart.svelte';
	import Avatar from '@/components/Avatar.svelte';
	import Board from '@/components/Board.svelte';
	import MatchList from '@/components/MatchList.svelte';
	import Stat from '@/components/Stat.svelte';
	import Toggle from '@/components/Toggle.svelte';
	import { favourites } from '@/lib/board';
	import { avg, orDash, percent, share } from '@/lib/format';
	import { getRouter } from '@/main';

	type Props = {
		player: PlayerDetail;
		/** from the url, 0 is all */
		start: number;
	};

	const { player: p, start: wanted }: Props = $props();

	const router = getRouter();

	/** what the url asks for if the player played it */
	const start = $derived(p.byStart.some(([s]) => s === wanted) ? wanted : 0);

	/** the choice goes into the url, so reload and back keep it */
	function choose(s: number) {
		const url =
			`/spieler/${encodeURIComponent(p.key)}` + (s ? `?start=${s}` : '');
		router.open(url, {}, { scrollY: window.scrollY });
	}

	const options = $derived([
		{ value: 0, label: 'Alle' },
		...p.byStart.map(([s]) => ({ value: s, label: String(s) })),
	]);

	const stats = $derived(
		start === 0
			? p.stats
			: (p.byStart.find(([s]) => s === start)?.[1] ?? p.stats),
	);

	const matches = $derived(
		start === 0
			? p.matches
			: p.matches.filter(m => m.settings.start === start),
	);

	const averages = $derived(
		p.averages
			.filter(([, , s]) => start === 0 || s === start)
			.map(([at, a]): [number, number] => [at, a]),
	);

	const favs = $derived(favourites(stats.hits, 5));
	const misses = $derived(stats.hits[0]?.[0] ?? 0);
	const segmentName = (s: number) => (s === 25 ? 'Bull' : String(s));
</script>

<header class="head">
	<Avatar name={p.name} userId={p.userId} avatar={p.avatar} size={5.5} ring />
	<div>
		<p class="eyebrow">{p.guest ? 'Gast' : 'Spieler'}</p>
		<h1>{p.name}</h1>
		<p class="muted">
			{stats.matches}
			{stats.matches === 1 ? 'Spiel' : 'Spiele'} · {stats.darts} Darts
		</p>
	</div>
</header>

<div class="bar">
	{#if p.byStart.length > 1}
		<Toggle label="Spielart" {options} value={start} onchange={choose} />
	{/if}
	{#if stats.darts > 0}
		<nav class="jump" aria-label="Auf dieser Seite">
			<a href="#trefferbild">Trefferbild ↓</a>
			<a href="#verlauf">Verlauf ↓</a>
			<a href="#spiele">Spiele ↓</a>
		</nav>
	{/if}
</div>

{#if stats.darts === 0}
	<p class="card empty">Noch keine Darts geworfen.</p>
{:else}
	<section class="tiles">
		<Stat
			lead
			label="Ø 3 Darts"
			value={avg(stats.average)}
			sub="{stats.points} Punkte"
		/>
		<Stat
			label="First 9 Ø"
			value={avg(stats.first9Average, stats.first9Darts)}
		/>
		<Stat
			label="Checkout"
			value={percent(stats.checkoutRate, stats.doubleTries)}
			sub="{stats.checkouts} von {stats.doubleTries} Darts auf ein Finish"
		/>
		<Stat label="Höchstes Finish" value={orDash(stats.bestFinish)} />
		<Stat
			label="Bestes Leg"
			value={orDash(stats.bestLeg)}
			sub={stats.bestLeg ? 'Darts' : 'noch kein Leg gewonnen'}
		/>
		<Stat
			label="180 · 140+ · 100+"
			value="{stats.max} · {stats.tonForties} · {stats.tons}"
			sub="Höchste Aufnahme {stats.highVisit}"
		/>
		<Stat
			label="Legs gewonnen"
			value="{stats.legsWon}/{stats.legs}"
			sub={stats.legs
				? `${Math.round((stats.legsWon / stats.legs) * 100)} %`
				: ''}
		/>
		<Stat
			label="Busts"
			value={stats.busts}
			sub="von {stats.visits} Aufnahmen"
		/>
	</section>

	<section class="card block board" id="trefferbild">
		<div class="board-map">
			<h2>Wohin die Darts gehen</h2>
			<Board hits={stats.hits} darts={stats.darts} />
		</div>

		<div class="favs">
			<h3 class="eyebrow">Lieblingsfelder</h3>
			<ol>
				{#each favs as f, i (f.segment)}
					<li>
						<span class="pos n">{i + 1}</span>
						<b class="seg n">{segmentName(f.segment)}</b>
						<span class="split muted">
							{#if f.segment === 25}
								25 {f.single} · Bull {f.double}
							{:else}
								S {f.single} · D {f.double} · T {f.triple}
							{/if}
						</span>
						<span class="count">
							<b class="n">{f.total}×</b>
							<small class="muted">
								{share(f.total, stats.darts)}
							</small>
						</span>
					</li>
				{/each}
			</ol>

			<div class="misses">
				<span class="eyebrow">Daneben</span>
				<b class="n">{misses}×</b>
				<small class="muted">
					{share(misses, stats.darts)} der Darts
				</small>
			</div>
		</div>
	</section>

	<section class="card block" id="verlauf">
		<h2>Durchschnitt pro Spiel</h2>
		{#if averages.length > 1}
			<AverageChart points={averages} overall={stats.average} />
		{:else}
			<p class="muted">Ab zwei Spielen gibt es hier eine Kurve.</p>
		{/if}
	</section>
{/if}

<section class="matches" id="spiele">
	<h2>Spiele</h2>
	{#if matches.length === 0}
		<p class="card empty">Keine Spiele.</p>
	{:else}
		<MatchList {matches} />
	{/if}
</section>

<style lang="scss">
	.head {
		display: flex;
		align-items: center;
		gap: 1.3rem;
		margin: 0.3rem 0 1.4rem 0.25rem;

		h1 {
			margin: 0.15rem 0 0.25rem;
			font-size: 2.4rem;
		}
	}

	.bar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.8rem 1.2rem;
		margin-bottom: 1rem;
	}

	.jump {
		display: flex;
		gap: 0.4rem;
		overflow-x: auto;

		a {
			flex: none;
			padding: 0.4rem 0.8rem;
			border-radius: 999px;
			box-shadow: inset 0 0 0 2px var(--ink-faint);
			font-size: 0.85rem;
			font-weight: 800;
			text-decoration: none;

			&:hover {
				box-shadow: inset 0 0 0 2px var(--ink);
			}
		}
	}

	section[id] {
		scroll-margin-top: 1rem;
	}

	.empty {
		padding: 1.2rem 1.4rem;
	}

	.tiles {
		display: grid;
		grid-template-columns: repeat(2, 1fr);
		gap: 0.6rem;

		@media (min-width: 48rem) {
			grid-template-columns: repeat(4, 1fr);
		}
	}

	.block {
		margin-top: 1.2rem;
		padding: 1.3rem 1.2rem 1.2rem;

		h2 {
			margin-bottom: 1rem;
		}
	}

	.board {
		display: grid;
		gap: 1.6rem;

		@media (min-width: 48rem) {
			grid-template-columns: 3fr 2fr;
			align-items: start;
		}
	}

	.favs {
		display: flex;
		flex-direction: column;
		gap: 0.8rem;

		@media (min-width: 48rem) {
			padding-top: 3rem;
		}

		ol {
			list-style: none;
		}

		li {
			display: grid;
			grid-template-columns: 1.4rem 3.2rem 1fr auto;
			align-items: center;
			gap: 0.5rem;
			padding: 0.5rem 0;
			border-bottom: 2px solid var(--line);
		}
	}

	.pos {
		font-size: 1.1rem;
		color: var(--ink-soft);
	}

	.seg {
		font-size: 1.9rem;
		line-height: 1;
	}

	.split {
		font-size: 0.8rem;
		font-weight: 600;
	}

	.count {
		display: flex;
		flex-direction: column;
		align-items: flex-end;

		b {
			font-size: 1.3rem;
			line-height: 1;
		}

		small {
			font-size: 0.75rem;
		}
	}

	.misses {
		display: flex;
		align-items: baseline;
		gap: 0.6rem;
		padding: 0.8rem 1rem;
		border-radius: 1.2rem;
		background-color: var(--paper-2);

		b {
			font-size: 1.6rem;
			line-height: 1;
		}

		small {
			margin-left: auto;
		}
	}

	.matches {
		margin-top: 2.2rem;

		h2 {
			margin-bottom: 0.9rem;
		}
	}
</style>
