<script lang="ts">
	import {
		createApiToken,
		removeApiToken,
		setApiTokenRights,
		type ApiToken,
		type MadeToken,
	} from '@/api/admin';
	import { message } from '@/api/lib';
	import { ago } from '@/lib/format';
	import Button from './Button.svelte';
	import Switch from './Switch.svelte';

	const { list }: { list: ApiToken[] } = $props();

	// svelte-ignore state_referenced_locally
	let all = $state<ApiToken[]>(list);
	let name = $state('');
	let busy = $state(false);
	let error = $state<string | null>(null);
	/** the token just made, only shown this once */
	let made = $state<MadeToken | null>(null);
	/** removing asks first: the second click does it */
	let asking = $state<number | null>(null);

	/** adds the token or replaces it in the list */
	function put(t: ApiToken) {
		all = all.some(o => o.id === t.id)
			? all.map(o => (o.id === t.id ? t : o))
			: [...all, t];
	}

	async function run(job: () => Promise<void>) {
		if (busy) return;
		busy = true;
		error = null;
		try {
			await job();
		} catch (e) {
			error = message(e);
		}
		asking = null;
		busy = false;
	}

	function remove(t: ApiToken) {
		if (asking !== t.id) asking = t.id;
		else
			run(async () => {
				await removeApiToken(t.id);
				all = all.filter(o => o.id !== t.id);
				if (made?.apiToken.id === t.id) made = null;
			});
	}

	function setRights(t: ApiToken, on: boolean) {
		run(async () => {
			// back on a failure, so the switch shows what the server has
			t.readStats = on;
			try {
				put(await setApiTokenRights(t.id, on));
			} catch (e) {
				t.readStats = !on;
				throw e;
			}
		});
	}

	function create(e: SubmitEvent) {
		e.preventDefault();
		run(async () => {
			made = await createApiToken(name, true);
			put(made.apiToken);
			name = '';
		});
	}
</script>

<section>
	<h2>
		API tokens <span class="muted n">{all.length}</span>
	</h2>
	<p class="muted intro">
		Other programs read Pfilomat with a token, like the office display. With
		“Read stats” a token reads the players, the matches and the winner of
		the week from <code>/api/stats/week</code>
		in the header
		<code>Authorization: Bearer</code>
	</p>

	{#if made}
		<div class="once" aria-live="polite">
			<p class="eyebrow">
				Token for “{made.apiToken.name}”, only shown now
			</p>
			<code>{made.token}</code>
			<button type="button" onclick={() => (made = null)}>Done</button>
		</div>
	{/if}

	<form class="card add-form" onsubmit={create}>
		<label>
			<span class="eyebrow">New token</span>
			<input
				bind:value={name}
				maxlength="40"
				placeholder="e.g. Office display"
				required
			/>
		</label>
		<Button type="submit" disabled={busy}>Add</Button>
	</form>

	{#if error}
		<p class="error" role="alert">{error}</p>
	{/if}

	<ul class="rows">
		{#each all as t (t.id)}
			<li class="card">
				<div class="who">
					<b>{t.name}</b>
					<span class="muted">Last used: {ago(t.lastSeen)}</span>
				</div>
				<Switch
					bind:checked={() => t.readStats, on => setRights(t, on)}
					disabled={busy}
				>
					Read stats
				</Switch>
				<Button
					variant={asking === t.id ? 'danger' : 'outline'}
					size="small"
					disabled={busy}
					onclick={() => remove(t)}
				>
					{asking === t.id ? 'Really remove?' : 'Remove'}
				</Button>
			</li>
		{/each}
	</ul>
</section>

<style lang="scss">
	section {
		margin-top: 2.4rem;
	}

	.intro {
		margin: 0.4rem 0 1rem;
		font-size: 0.9rem;

		code {
			font-size: 0.85em;
			font-weight: 700;
			color: var(--ink);
		}
	}

	.error {
		margin-bottom: 1rem;
	}
</style>
