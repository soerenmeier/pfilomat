<script module lang="ts">
	import { matches as loadMatches } from '@/api/matches';
	import { players as loadPlayers } from '@/api/players';

	export async function loadProps() {
		const [list, latest] = await Promise.all([
			loadPlayers(),
			loadMatches(),
		]);
		return { players: list, latest };
	}
</script>

<script lang="ts">
	import type { Summary } from '@/api/matches';
	import type { PlayerSummary } from '@/api/players';
	import Avatar from '@/components/Avatar.svelte';
	import MatchList from '@/components/MatchList.svelte';
	import { avg, orDash, percent } from '@/lib/format';

	type Props = {
		players: PlayerSummary[];
		latest: Summary[];
	};

	const { players, latest }: Props = $props();

	/** users first, then the guests, each by their average */
	const ranking = $derived(
		[...players].sort(
			(a, b) =>
				Number(a.guest) - Number(b.guest) ||
				Number(b.stats.darts > 0) - Number(a.stats.darts > 0) ||
				b.stats.average - a.stats.average,
		),
	);

	const LATEST = 8;
</script>

<section>
	<p class="eyebrow">Who throws how</p>
	<h1>Overview</h1>
	<p class="lead muted">
		Tap a player for all the numbers, the curve and where their darts go.
	</p>

	{#if ranking.length === 0}
		<p class="card empty">Nobody has played yet.</p>
	{:else}
		<div class="ranking">
			<!-- the column names, only on wide screens -->
			<div class="cols" aria-hidden="true">
				<span class="rank">#</span>
				<span class="who">Player</span>
				<span>Ø</span>
				<span>First 9 Ø</span>
				<span>Legs</span>
				<span>180</span>
				<span>Best finish</span>
				<span>Checkout</span>
				<span></span>
			</div>

			<ol>
				{#each ranking as p, i (p.key)}
					<li>
						<a href="/players/{p.key}" class="row">
							<span class="rank n">{i + 1}</span>
							<span class="who">
								<Avatar
									name={p.name}
									userId={p.userId}
									avatar={p.avatar}
									size={2.8}
								/>
								<span class="name">
									<b>{p.name}</b>
									{#if p.guest}<span class="guest">
											Guest
										</span>{/if}
								</span>
							</span>
							<span class="avg">
								<b class="n">
									{avg(p.stats.average, p.stats.darts)}
								</b>
								<small class="eyebrow">Ø</small>
							</span>
							<dl class="facts">
								<div>
									<dt>First 9</dt>
									<dd class="n">
										{avg(
											p.stats.first9Average,
											p.stats.first9Darts,
										)}
									</dd>
								</div>
								<div>
									<dt>Legs</dt>
									<dd class="n">
										{p.stats.legsWon}
										<span class="of">/{p.stats.legs}</span>
									</dd>
								</div>
								<div>
									<dt>180</dt>
									<dd class="n">{p.stats.max}</dd>
								</div>
								<div>
									<dt>Finish</dt>
									<dd class="n">
										{orDash(p.stats.bestFinish)}
									</dd>
								</div>
								<div>
									<dt>Checkout</dt>
									<dd class="n">
										{percent(
											p.stats.checkoutRate,
											p.stats.doubleTries,
										)}
									</dd>
								</div>
							</dl>
							<span class="chevron" aria-hidden="true">›</span>
						</a>
					</li>
				{/each}
			</ol>
		</div>
	{/if}
</section>

<section class="latest">
	<div class="head">
		<h2>Latest matches</h2>
		<a href="/matches">All matches ›</a>
	</div>
	{#if latest.length === 0}
		<p class="card empty">
			No matches yet. They come from the Surface at the board.
		</p>
	{:else}
		<MatchList matches={latest.slice(0, LATEST)} />
	{/if}
</section>

<style lang="scss">
	$wide: 60rem;

	h1 {
		margin: 0.2rem 0 0.3rem;
	}

	.lead {
		margin-bottom: 1.2rem;
		font-size: 0.95rem;
	}

	.empty {
		padding: 1.2rem 1.4rem;
	}

	ol {
		list-style: none;
		display: flex;
		flex-direction: column;
		gap: 0.6rem;

		@media (min-width: $wide) {
			gap: 0.4rem;
		}
	}

	/* phones: a card per player, the numbers in a row below. Wide: one line
	   per player like a table, the facts become columns */
	.row {
		display: grid;
		grid-template-columns: 1.4rem 1fr auto 1rem;
		grid-template-areas:
			'rank who avg chev'
			'facts facts facts facts';
		align-items: center;
		gap: 0.4rem 0.75rem;
		padding: 0.9rem 0.9rem 0.9rem 0.8rem;
		border-radius: var(--radius);
		background-color: var(--card);
		border: var(--outline);
		box-shadow: var(--shadow);
		text-decoration: none;
		transition:
			box-shadow 0.08s,
			background-color 0.15s,
			transform 0.08s;

		&:hover {
			background-color: var(--yellow-soft);

			.chevron {
				background-color: var(--yellow);
				color: var(--ink);
			}
		}

		&:active {
			transform: translate(2px, 2px);
			box-shadow: var(--shadow-small);
		}
	}

	/* the leader: yellow with dots, like the first in the order */
	li:first-child .row {
		background: var(--dots), var(--yellow);
		background-size:
			10px 10px,
			auto;
	}

	.cols {
		display: none;
	}

	.rank {
		grid-area: rank;
		font-size: 1.6rem;
		text-align: center;
		color: var(--ink-soft);
	}

	li:first-child .rank {
		color: var(--ink);
	}

	.who {
		grid-area: who;
		display: flex;
		align-items: center;
		gap: 0.7rem;
		min-width: 0;
	}

	.name {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.15rem 0.5rem;
		min-width: 0;

		b {
			font-size: 1.1rem;
			font-weight: 800;
		}
	}

	.guest {
		padding: 0.05rem 0.5rem;
		border-radius: 999px;
		border: 2px solid var(--ink-soft);
		font-size: 0.65rem;
		font-weight: 800;
		letter-spacing: 0.15em;
		text-transform: uppercase;
		color: var(--ink-soft);
	}

	.avg {
		grid-area: avg;
		display: flex;
		flex-direction: column;
		align-items: flex-end;

		b {
			font-size: 2.2rem;
			line-height: 0.95;
			padding-top: 0.12em;
		}

		small {
			font-size: 0.65rem;
		}
	}

	.chevron {
		grid-area: chev;
		display: grid;
		place-items: center;
		width: 1.6rem;
		height: 1.6rem;
		margin-left: -0.3rem;
		border-radius: 50%;
		background-color: var(--card);
		border: 2px solid var(--ink);
		font-size: 1.3rem;
		font-weight: 800;
		line-height: 1;
		color: var(--ink-soft);
		transition: background-color 0.15s;
	}

	.facts {
		grid-area: facts;
		display: grid;
		grid-template-columns: repeat(5, 1fr);
		gap: 0.3rem;
		margin-top: 0.35rem;
		padding-top: 0.6rem;
		border-top: 2px solid var(--line);

		div {
			display: flex;
			flex-direction: column;
			align-items: center;
		}

		dt {
			font-size: 0.6rem;
			font-weight: 700;
			letter-spacing: 0.1em;
			text-transform: uppercase;
			color: var(--ink-soft);
			white-space: nowrap;
		}

		dd {
			font-size: 1.2rem;
		}
	}

	.of {
		color: var(--ink-soft);
	}

	@media (min-width: $wide) {
		.row,
		.cols {
			grid-template-columns:
				2.2rem minmax(10rem, 1fr)
				5rem 5rem 5rem 3rem 6.5rem 5.5rem 1.6rem;
			grid-template-areas: none;
			gap: 0 1rem;
		}

		.row {
			padding: 0.55rem 1rem 0.55rem 0.8rem;
			border-radius: 999px;
		}

		.row > *,
		.cols > * {
			grid-area: auto;
		}

		.cols {
			display: grid;
			align-items: end;
			padding: 0 1rem 0.4rem 0.8rem;
			font-size: 0.68rem;
			font-weight: 700;
			letter-spacing: 0.12em;
			text-transform: uppercase;
			text-align: right;
			color: var(--ink-soft);

			.rank {
				font-size: inherit;
				text-align: center;
			}

			.who {
				text-align: left;
			}
		}

		.avg {
			small {
				display: none;
			}

			b {
				font-size: 2rem;
			}
		}

		/* the facts become the columns of the row */
		.facts {
			display: contents;

			div {
				align-items: flex-end;
			}

			dt {
				display: none;
			}

			dd {
				font-size: 1.35rem;
			}
		}

		.chevron {
			margin-left: 0;
		}
	}

	.latest {
		margin-top: 2.5rem;
	}

	.head {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		margin-bottom: 0.9rem;

		a {
			font-weight: 700;
		}
	}
</style>
