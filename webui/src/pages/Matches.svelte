<script module lang="ts">
	import { matches } from '@/api/matches';

	/** ?archived=1 adds the archived matches, for admins */
	export async function loadProps({ archived: on }: { archived?: string }) {
		const archived = on === '1';
		return { first: await matches(undefined, archived), archived };
	}
</script>

<script lang="ts">
	import { message } from '@/api/lib';
	import { PAGE, type Summary } from '@/api/matches';
	import Button from '@/components/Button.svelte';
	import MatchList from '@/components/MatchList.svelte';
	import Switch from '@/components/Switch.svelte';
	import { getSession } from '@/lib/Session.svelte';
	import { getRouter } from '@/main';

	const { first, archived }: { first: Summary[]; archived: boolean } =
		$props();

	const session = getSession();
	const router = getRouter();

	/** in the url, so reload and back keep it */
	function showArchived(on: boolean) {
		router.open(on ? '/matches?archived=1' : '/matches');
	}

	// svelte-ignore state_referenced_locally
	let list = $state<Summary[]>(first);
	// svelte-ignore state_referenced_locally
	let more = $state(first.length >= PAGE);
	let loading = $state(false);
	let error = $state<string | null>(null);

	async function loadMore() {
		if (loading || list.length === 0) return;
		loading = true;
		error = null;
		try {
			const next = await matches(list[list.length - 1].id, archived);
			list = [...list, ...next];
			more = next.length >= PAGE;
		} catch (e) {
			error = message(e);
		}
		loading = false;
	}
</script>

<p class="eyebrow">From the Surface at the board</p>
<div class="title">
	<h1>Matches</h1>
	{#if session.user?.isAdmin}
		<Switch bind:checked={() => archived, showArchived}>
			Show archived
		</Switch>
	{/if}
</div>

{#if list.length === 0}
	<p class="card empty">No matches yet.</p>
{:else}
	<MatchList matches={list} />
{/if}

{#if error}
	<p class="error" role="alert">{error}</p>
{/if}

{#if more}
	<div class="more">
		<Button variant="outline" onclick={loadMore} disabled={loading}>
			{loading ? 'Loading …' : 'Load more'}
		</Button>
	</div>
{/if}

<style lang="scss">
	.title {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: 0.4rem 1rem;
		margin: 0.2rem 0 1.2rem;
	}

	.empty {
		padding: 1.2rem 1.4rem;
	}

	.error {
		margin-top: 1rem;
	}

	.more {
		display: flex;
		justify-content: center;
		margin-top: 1.4rem;
	}
</style>
