<script lang="ts">
	import { shownAt, winner, type Summary } from '@/api/matches';
	import { formatDay, formatTime } from '@/lib/format';
	import Avatar from './Avatar.svelte';

	const { matches }: { matches: Summary[] } = $props();
</script>

<div class="card wrap">
	<table>
		<thead>
			<tr>
				<th class="date">Date</th>
				<th class="mode">Game</th>
				<th class="players">Players</th>
				<th class="legs">Legs</th>
				<th class="winner">Winner</th>
				<th class="chev"><span class="sr-only">Open</span></th>
			</tr>
		</thead>
		<tbody>
			{#each matches as m (m.id)}
				{@const w = winner(m)}
				<tr class:archived={m.archived}>
					<td class="date">
						<!-- covers the whole row, the players are links above it -->
						<a
							href="/matches/{encodeURIComponent(m.id)}"
							class="open"
						>
							<span class="day">{formatDay(shownAt(m))}</span>
							<span class="time muted">
								{formatTime(shownAt(m))}
							</span>
						</a>
					</td>
					<td class="mode">
						<span class="tag n">{m.settings.start}</span>
						{#if !m.ended}
							<span class="live small">live</span>
						{/if}
						{#if m.archived}
							<span class="archived-tag">archived</span>
						{/if}
					</td>
					<td class="players">
						<ul>
							{#each m.players as p, i (p.key)}
								<li class:won={w === i}>
									<a href="/players/{p.key}" class="player">
										<Avatar
											name={p.name}
											userId={p.userId}
											avatar={p.avatar}
											size={1.5}
										/>
										<span class="name">{p.name}</span>
										{#if p.guest}
											<span class="guest" title="Guest">
												G
											</span>
										{/if}
									</a>
									<b class="pl-legs n">{p.legsWon}</b>
								</li>
							{/each}
						</ul>
					</td>
					<td class="legs n">
						{#each m.players as p, i (p.key)}
							{#if i > 0}<span class="sep">:</span>{/if}
							<span class:lead={w === i}>{p.legsWon}</span>
						{/each}
					</td>
					<td class="winner">
						{#if !m.ended}
							<span class="live">live</span>
						{:else if w !== null}
							{@const p = m.players[w]}
							<span class="champ">
								<Avatar
									name={p.name}
									userId={p.userId}
									avatar={p.avatar}
									size={1.7}
									ring
								/>
								<b>{p.name}</b>
							</span>
						{:else}
							<span class="muted">–</span>
						{/if}
					</td>
					<td class="chev" aria-hidden="true">›</td>
				</tr>
			{/each}
		</tbody>
	</table>
</div>

<style lang="scss">
	.wrap {
		padding: 0.3rem 0.6rem;
	}

	table {
		width: 100%;
		border-collapse: collapse;
	}

	th {
		padding: 0.7rem 0.6rem 0.5rem;
		font-size: 0.68rem;
		font-weight: 700;
		letter-spacing: 0.14em;
		text-transform: uppercase;
		text-align: left;
		color: var(--red);
		white-space: nowrap;
	}

	tbody tr {
		/* the anchor for the link over the whole row */
		position: relative;
		border-top: 2px solid var(--line);
		transition: background-color 0.12s;

		&:hover {
			background-color: var(--yellow-soft);

			.chev {
				color: var(--ink);
			}
		}
	}

	td {
		padding: 0.55rem 0.6rem;
		vertical-align: middle;
	}

	.open {
		display: flex;
		flex-direction: column;
		text-decoration: none;
		white-space: nowrap;

		&::after {
			content: '';
			position: absolute;
			inset: 0;
		}

		&:focus-visible {
			outline: none;

			&::after {
				outline: 3px solid var(--yellow);
				outline-offset: -3px;
				border-radius: 0.8rem;
			}
		}
	}

	.day {
		font-weight: 700;
	}

	.time {
		font-size: 0.8rem;
	}

	td.mode {
		white-space: nowrap;
	}

	th.date {
		width: 7.5rem;
	}

	th.mode {
		width: 4.5rem;
	}

	th.legs {
		width: 7rem;
	}

	th.winner {
		width: 11rem;
	}

	.tag {
		display: inline-block;
		padding: 0.05rem 0.5rem;
		border-radius: 0.5rem;
		border: 2px solid var(--ink);
		background-color: var(--card);
		font-size: 1rem;
		padding-top: 0.15rem;
	}

	.live {
		display: inline-block;
		padding: 0.15rem 0.6rem;
		border-radius: 999px;
		background-color: var(--yellow);
		border: 2px solid var(--ink);
		font-size: 0.68rem;
		font-weight: 800;
		letter-spacing: 0.15em;
		text-transform: uppercase;

		&.small {
			display: none;
		}
	}

	tr.archived {
		opacity: 0.6;
	}

	.archived-tag {
		display: inline-block;
		padding: 0.05rem 0.45rem;
		border-radius: 999px;
		box-shadow: inset 0 0 0 2px var(--ink-faint);
		font-size: 0.6rem;
		font-weight: 800;
		letter-spacing: 0.12em;
		text-transform: uppercase;
		color: var(--ink-soft);
	}

	td.players ul {
		list-style: none;
		display: flex;
		flex-wrap: wrap;
		gap: 0.3rem 1rem;
	}

	td.players li {
		display: flex;
		align-items: center;
		gap: 0.35rem;
		min-width: 0;

		&.won .name {
			font-weight: 800;
		}
	}

	/* above the link of the row */
	.player {
		position: relative;
		z-index: 1;
		display: flex;
		align-items: center;
		gap: 0.4rem;
		min-width: 0;
		text-decoration: none;

		&:hover .name {
			text-decoration: underline;
			text-decoration-thickness: 2px;
			text-underline-offset: 0.15em;
		}
	}

	.name {
		font-weight: 600;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.guest {
		display: grid;
		place-items: center;
		width: 1rem;
		height: 1rem;
		border-radius: 50%;
		box-shadow: inset 0 0 0 1.5px var(--ink-faint);
		font-size: 0.6rem;
		font-weight: 800;
		color: var(--ink-soft);
	}

	/* the legs beside the names, only on phones */
	.pl-legs {
		display: none;
	}

	td.legs {
		font-size: 1.5rem;
		white-space: nowrap;
		color: var(--ink-soft);

		.lead {
			color: var(--ink);
		}

		.sep {
			margin: 0 0.2rem;
			font-size: 1.1rem;
			vertical-align: 0.15em;
		}
	}

	.champ {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		white-space: nowrap;

		b {
			font-weight: 800;
		}
	}

	.chev {
		width: 1.5rem;
		font-size: 1.4rem;
		font-weight: 800;
		text-align: right;
		color: var(--ink-faint);
	}

	/* phones: two lines per match, the date and game, then the players */
	@media (max-width: 40rem) {
		.wrap {
			padding: 0.2rem 0.9rem;
		}

		thead {
			display: none;
		}

		tbody tr {
			display: grid;
			grid-template-columns: auto 1fr auto;
			grid-template-areas:
				'date mode chev'
				'players players chev';
			align-items: center;
			gap: 0.3rem 0.6rem;
			padding: 0.6rem 0;

			&:first-child {
				border-top: none;
			}

			&:hover {
				background-color: transparent;
			}
		}

		td {
			padding: 0;
		}

		td.date {
			grid-area: date;
		}

		.open {
			flex-direction: row;
			gap: 0.4rem;
			font-size: 0.85rem;
		}

		.time {
			font-size: inherit;
		}

		td.mode {
			grid-area: mode;
			display: flex;
			align-items: center;
			gap: 0.4rem;
		}

		.tag {
			padding: 0 0.35rem;
			font-size: 0.9rem;
		}

		.live.small {
			display: inline-block;
			padding: 0.05rem 0.45rem;
			font-size: 0.6rem;
		}

		td.players {
			grid-area: players;
			min-width: 0;
		}

		td.players ul {
			gap: 0.25rem 0.8rem;
		}

		.pl-legs {
			display: inline;
			font-size: 1.15rem;
			line-height: 1;
			color: var(--ink-soft);
		}

		td.players li.won .pl-legs {
			color: var(--ink);
		}

		td.legs,
		td.winner {
			display: none;
		}

		.chev {
			grid-area: chev;
			width: auto;
		}
	}
</style>
