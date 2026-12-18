<script lang="ts">
	import {
		createApiToken,
		changeApiToken,
		removeApiToken,
		TOKEN_KINDS,
		type ApiToken,
		type MadeToken,
		type TokenKind,
	} from '@/api/admin';
	import { message } from '@/api/lib';
	import { ago } from '@/lib/format';
	import Button from './Button.svelte';
	import Switch from './Switch.svelte';

	const { list }: { list: ApiToken[] } = $props();

	// svelte-ignore state_referenced_locally
	let all = $state<ApiToken[]>(list);
	let name = $state('');
	let kind = $state<TokenKind>('week');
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

	function change(t: ApiToken, kind: TokenKind, active: boolean) {
		run(async () => {
			// back on a failure, so the row shows what the server has
			const before = { kind: t.kind, active: t.active };
			Object.assign(t, { kind, active });
			try {
				put(await changeApiToken(t.id, kind, active));
			} catch (e) {
				Object.assign(t, before);
				throw e;
			}
		});
	}

	function create(e: SubmitEvent) {
		e.preventDefault();
		run(async () => {
			made = await createApiToken(name, kind);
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
		Other programs read Pfilomat with a token, like the office display. It
		only reads, never changes anything: “Winner of the week” reads only
		<code>/api/stats/week</code>
		and “All stats” also the players and the matches. The token goes in the header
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
		<label class="kind">
			<span class="eyebrow">Reads</span>
			<select bind:value={kind}>
				{#each TOKEN_KINDS as k (k.value)}
					<option value={k.value}>{k.label}</option>
				{/each}
			</select>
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
				<select
					aria-label="What {t.name} reads"
					bind:value={() => t.kind, k => change(t, k, t.active)}
					disabled={busy}
				>
					{#each TOKEN_KINDS as k (k.value)}
						<option value={k.value}>{k.label}</option>
					{/each}
				</select>
				<Switch
					bind:checked={() => t.active, on => change(t, t.kind, on)}
					disabled={busy}
				>
					Active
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

	.add-form .kind {
		flex: 0 1 14rem;
	}

	.rows select {
		width: auto;
	}
</style>
