<script module lang="ts">
	import { match } from '@/api/matches';

	export async function loadProps({ id }: { id: string }) {
		return { match: await match(decodeURIComponent(id)) };
	}
</script>

<script lang="ts">
	import {
		after,
		rounds,
		shownAt,
		winner,
		type MatchDetail,
	} from '@/api/matches';
	import { archiveMatch } from '@/api/admin';
	import { message } from '@/api/lib';
	import Avatar from '@/components/Avatar.svelte';
	import Button from '@/components/Button.svelte';
	import { avg, formatDate, formatTime, orDash, percent } from '@/lib/format';
	import { getSession } from '@/lib/Session.svelte';

	const { match: m }: { match: MatchDetail } = $props();

	const session = getSession();

	// svelte-ignore state_referenced_locally
	let archived = $state(m.archived);
	let archiving = $state(false);
	let error = $state<string | null>(null);

	/** an admin takes a match out of the stats instead of deleting it */
	async function setArchived(on: boolean) {
		if (archiving) return;
		archiving = true;
		error = null;
		try {
			await archiveMatch(m.id, on);
			archived = on;
		} catch (e) {
			error = message(e);
		}
		archiving = false;
	}

	const won = $derived(winner(m));
	const names = $derived(m.players.map(p => p.name));

	const rows: { label: string; value: (i: number) => string }[] = [
		{ label: 'Ø', value: i => avg(m.stats[i].average, m.stats[i].darts) },
		{
			label: 'First 9 Ø',
			value: i => avg(m.stats[i].first9Average, m.stats[i].first9Darts),
		},
		{
			label: 'Checkout',
			value: i =>
				percent(m.stats[i].checkoutRate, m.stats[i].doubleTries),
		},
		{ label: 'Best finish', value: i => orDash(m.stats[i].bestFinish) },
		{ label: 'Best leg (darts)', value: i => orDash(m.stats[i].bestLeg) },
		{ label: 'Best visit', value: i => orDash(m.stats[i].highVisit) },
		{
			label: '180 · 140+ · 100+',
			value: i =>
				`${m.stats[i].max} · ${m.stats[i].tonForties} · ${m.stats[i].tons}`,
		},
		{ label: 'Darts', value: i => String(m.stats[i].darts) },
		{ label: 'Busts', value: i => String(m.stats[i].busts) },
	];
</script>

<header class="head">
	<p class="eyebrow">
		{formatDate(shownAt(m))} · {formatTime(shownAt(m))}
	</p>
	<h1>
		<span class="n">{m.settings.start}</span>
		{m.settings.doubleOut ? 'Double-Out' : 'Single-Out'}
	</h1>
	{#if !m.ended}
		<span class="live">live</span>
	{/if}
	{#if archived}
		<span class="archived">Archived</span>
	{/if}
	{#if session.user?.isAdmin}
		<span class="admin">
			<Button
				variant="outline"
				size="small"
				disabled={archiving}
				onclick={() => setArchived(!archived)}
				title={archived
					? 'Counts in the stats again'
					: 'Take it out of the stats and lists'}
			>
				{archived ? 'Restore' : 'Archive'}
			</Button>
		</span>
	{/if}
</header>

{#if error}
	<p class="error" role="alert">{error}</p>
{/if}

{#if archived}
	<p class="card archived-note">
		This match is archived: it counts in no stats and is in no list, only
		admins can open it.
	</p>
{/if}

<section class="score" style:--cols={m.players.length}>
	{#each m.players as p, i (p.key)}
		<a href="/players/{p.key}" class="player" class:winner={won === i}>
			<Avatar
				name={p.name}
				userId={p.userId}
				avatar={p.avatar}
				size={3.4}
			/>
			<span class="name">
				{p.name}
				<span class="chev">›</span>
			</span>
			<b class="legs n">{p.legsWon}</b>
			<span class="eyebrow">{p.legsWon === 1 ? 'Leg' : 'Legs'}</span>
		</a>
	{/each}
</section>

<section class="card stats">
	<table>
		<thead>
			<tr>
				<th></th>
				{#each names as n, i (i)}
					<th><a href="/players/{m.players[i].key}">{n}</a></th>
				{/each}
			</tr>
		</thead>
		<tbody>
			{#each rows as r (r.label)}
				<tr>
					<th scope="row">{r.label}</th>
					{#each names as _, i (i)}
						<td class="n">{r.value(i)}</td>
					{/each}
				</tr>
			{/each}
		</tbody>
	</table>
</section>

{#each m.legs as leg, l (l)}
	{#if leg.visits.length > 0}
		<section class="card leg">
			<div class="leg-head">
				<h2>Leg {l + 1}</h2>
				<p class="muted">
					{names[leg.starter]} throws first
					{#if leg.winner !== null}
						· <b class="won">won by {names[leg.winner]}</b>
					{:else}
						· still open
					{/if}
				</p>
			</div>

			<div class="scroll">
				<table class="visits">
					<thead>
						<tr>
							<th class="round">Round</th>
							{#each names as n, i (i)}
								<th class:starter={i === leg.starter}>{n}</th>
							{/each}
						</tr>
					</thead>
					<tbody>
						{#each rounds(leg, m.players.length) as row, k (k)}
							<tr>
								<td class="round n">{k + 1}</td>
								{#each row as v, i (i)}
									<td>
										{#if v}
											<div
												class="visit"
												class:bust={v.bust}
												class:checkout={v.checkout}
											>
												<span class="darts">
													{v.darts.join(' ')}
												</span>
												<span class="line">
													<b class="points n">
														{v.points}
													</b>
													<span class="rest n">
														{#if v.bust}Bust{:else if v.checkout}Check{:else}{after(
																v,
															)}{/if}
													</span>
												</span>
											</div>
										{/if}
									</td>
								{/each}
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		</section>
	{/if}
{/each}

<p class="inputs muted">
	{m.inputs} inputs typed on the device, {m.undos}× undone.
</p>

<style lang="scss">
	.head {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.2rem 0.8rem;
		margin-bottom: 1.2rem;

		.eyebrow {
			width: 100%;
		}

		h1 .n {
			font-size: 2.8rem;
		}
	}

	.live {
		padding: 0.2rem 0.7rem;
		border-radius: 999px;
		background-color: var(--yellow);
		border: 2px solid var(--ink);
		font-size: 0.75rem;
		font-weight: 800;
		letter-spacing: 0.15em;
		text-transform: uppercase;
	}

	.archived {
		padding: 0.15rem 0.65rem;
		border-radius: 999px;
		border: 2px solid var(--ink-soft);
		font-size: 0.75rem;
		font-weight: 800;
		letter-spacing: 0.15em;
		text-transform: uppercase;
		color: var(--ink-soft);
	}

	.admin {
		margin-left: auto;
	}

	.error {
		margin-bottom: 1rem;
	}

	.archived-note {
		margin-bottom: 1rem;
		padding: 0.9rem 1.2rem;
		font-size: 0.9rem;
	}

	.score {
		display: grid;
		grid-template-columns: repeat(var(--cols), 1fr);
		gap: 0.6rem;
	}

	.player {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.3rem;
		min-width: 0;
		padding: 1rem 0.5rem 0.9rem;
		border-radius: var(--radius);
		background-color: var(--card);
		border: var(--outline);
		box-shadow: var(--shadow);
		text-decoration: none;
		transition: background-color 0.15s;

		&:hover {
			background-color: var(--yellow-soft);
		}

		.chev {
			color: var(--ink-soft);
		}

		/* the winner: halftone green, the legs in comic lettering */
		&.winner {
			background: var(--dots), var(--green);
			color: var(--on-green);

			.legs {
				color: var(--yellow);
				-webkit-text-stroke: 5px var(--ink);
				paint-order: stroke fill;
				text-shadow: 3px 3px 0 var(--ink);
			}

			.eyebrow,
			.chev {
				color: var(--on-green-soft);
			}

			&:hover {
				background: var(--dots), var(--green-2);
			}
		}
	}

	.name {
		max-width: 100%;
		font-weight: 800;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.legs {
		font-size: 3.2rem;
		line-height: 0.9;
		padding-top: 0.12em;
	}

	.stats {
		margin-top: 1rem;
		padding: 0.6rem 1rem;
		overflow-x: auto;

		table {
			width: 100%;
			border-collapse: collapse;
		}

		th,
		td {
			padding: 0.45rem 0.4rem;
			text-align: right;
		}

		thead th {
			font-weight: 800;
			white-space: nowrap;

			a {
				text-decoration: none;

				&:hover {
					text-decoration: underline;
					text-decoration-thickness: 2px;
				}
			}
		}

		tbody th {
			text-align: left;
			font-size: 0.7rem;
			font-weight: 700;
			letter-spacing: 0.12em;
			text-transform: uppercase;
			color: var(--ink-soft);
		}

		td {
			font-size: 1.25rem;
		}

		tbody tr {
			border-top: 2px solid var(--line);
		}
	}

	.leg {
		margin-top: 1rem;
		padding: 1.1rem 1rem 0.8rem;
	}

	.leg-head {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: 0.2rem 0.8rem;
		margin-bottom: 0.6rem;

		.won {
			color: var(--ink);
		}
	}

	.scroll {
		overflow-x: auto;
	}

	.visits {
		width: 100%;
		border-collapse: collapse;
		table-layout: fixed;

		th {
			padding: 0.4rem 0.3rem;
			font-size: 0.85rem;
			font-weight: 800;
			text-align: left;
			white-space: nowrap;
			overflow: hidden;
			text-overflow: ellipsis;

			&.starter::after {
				content: ' •';
				color: var(--orange);
			}
		}

		.round {
			width: 3.4rem;
			font-size: 0.65rem;
			letter-spacing: 0.06em;
			text-transform: uppercase;
			color: var(--ink-soft);
		}

		td.round {
			font-size: 1rem;
			letter-spacing: 0;
		}

		td {
			padding: 0.2rem 0.3rem;
			border-top: 2px solid var(--line);
			vertical-align: top;
		}
	}

	.visit {
		display: flex;
		flex-direction: column;
		padding: 0.25rem 0.45rem;
		border-radius: 0.7rem;
		min-width: 4.4rem;
		max-width: 9rem;
	}

	.darts {
		font-size: 0.72rem;
		font-weight: 700;
		color: var(--ink-soft);
		white-space: nowrap;
	}

	.line {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 0.4rem;
	}

	.points {
		font-size: 1.35rem;
		line-height: 1.1;
	}

	.rest {
		font-size: 1rem;
		color: var(--ink-soft);
	}

	.bust {
		.darts,
		.points {
			text-decoration: line-through;
			text-decoration-color: var(--red);
			text-decoration-thickness: 2px;
		}

		.rest {
			color: var(--red);
		}
	}

	.checkout {
		background-color: var(--yellow);

		.darts,
		.rest {
			color: var(--ink);
		}
	}

	.inputs {
		margin-top: 1.2rem;
		font-size: 0.9rem;
		text-align: center;
	}
</style>
