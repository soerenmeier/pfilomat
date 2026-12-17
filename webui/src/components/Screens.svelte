<script lang="ts">
	import {
		createScreen,
		newScreenToken,
		removeScreen,
		type Screen,
		type ScreenToken,
	} from '@/api/admin';
	import { message } from '@/api/lib';
	import { ago } from '@/lib/format';
	import Button from './Button.svelte';

	const { list }: { list: Screen[] } = $props();

	// svelte-ignore state_referenced_locally
	let all = $state<Screen[]>(list);
	let name = $state('');
	let saving = $state(false);
	let error = $state<string | null>(null);

	/** the token just made, only shown this once */
	let created = $state<{ name: string; token: string } | null>(null);
	/** the screen asked for a new token or to be removed, a second click
	 * does it */
	let asking = $state<{ id: number; what: 'token' | 'remove' } | null>(null);

	async function make(req: () => Promise<ScreenToken>) {
		saving = true;
		error = null;
		try {
			const res = await req();
			created = { name: res.screen.name, token: res.token };
			all = [...all.filter(s => s.id !== res.screen.id), res.screen].sort(
				(a, b) => a.name.localeCompare(b.name),
			);
		} catch (e) {
			error = message(e);
		}
		asking = null;
		saving = false;
	}

	async function create(e: SubmitEvent) {
		e.preventDefault();
		if (saving) return;
		await make(async () => {
			const res = await createScreen(name);
			name = '';
			return res;
		});
	}

	/** the old token stops working */
	async function newToken(s: Screen) {
		if (saving) return;
		if (asking?.id !== s.id || asking.what !== 'token') {
			asking = { id: s.id, what: 'token' };
			return;
		}
		await make(() => newScreenToken(s.id));
	}

	async function remove(s: Screen) {
		if (saving) return;
		if (asking?.id !== s.id || asking.what !== 'remove') {
			asking = { id: s.id, what: 'remove' };
			return;
		}
		saving = true;
		error = null;
		try {
			await removeScreen(s.id);
			all = all.filter(o => o.id !== s.id);
			if (created?.name === s.name) created = null;
		} catch (e) {
			error = message(e);
		}
		asking = null;
		saving = false;
	}
</script>

<section class="screens">
	<h2>
		Screens <span class="muted n">{all.length}</span>
	</h2>
	<p class="muted intro">
		A screen elsewhere, like the office display, reads the winner of the
		week with its token. It can't read or change anything else.
	</p>

	{#if created}
		<div class="token" aria-live="polite">
			<p class="eyebrow">Token for “{created.name}”</p>
			<code>{created.token}</code>
			<p>
				Only shown now. The screen sends it as
				<b>Authorization: Bearer …</b>
				to
				<b>/api/screen/darts</b>
				.
			</p>
			<button
				type="button"
				class="close"
				onclick={() => (created = null)}
			>
				Done
			</button>
		</div>
	{/if}

	<form class="card add" onsubmit={create}>
		<label>
			<span class="eyebrow">New screen</span>
			<input
				bind:value={name}
				maxlength="40"
				placeholder="e.g. Office display"
				required
			/>
		</label>
		<Button type="submit" disabled={saving}>Add</Button>
	</form>

	{#if error}
		<p class="error" role="alert">{error}</p>
	{/if}

	{#if all.length > 0}
		<ul>
			{#each all as s (s.id)}
				<li class="card screen">
					<div class="who">
						<b>{s.name}</b>
						<span class="muted">Last read: {ago(s.lastSeen)}</span>
					</div>
					<div class="actions">
						<Button
							variant={asking?.id === s.id &&
							asking.what === 'token'
								? 'danger'
								: 'outline'}
							size="small"
							disabled={saving}
							onclick={() => newToken(s)}
						>
							{asking?.id === s.id && asking.what === 'token'
								? 'Replace the token?'
								: 'New token'}
						</Button>
						<Button
							variant={asking?.id === s.id &&
							asking.what === 'remove'
								? 'danger'
								: 'outline'}
							size="small"
							disabled={saving}
							onclick={() => remove(s)}
						>
							{asking?.id === s.id && asking.what === 'remove'
								? 'Really remove?'
								: 'Remove'}
						</Button>
					</div>
				</li>
			{/each}
		</ul>
	{/if}
</section>

<style lang="scss">
	.screens {
		margin-top: 2.4rem;
	}

	h2 {
		margin-bottom: 0.4rem;
	}

	.intro {
		margin-bottom: 1rem;
		font-size: 0.9rem;
	}

	.token {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 0.7rem;
		margin-bottom: 1rem;
		padding: 1.2rem 1.3rem;
		border-radius: var(--radius);
		border: var(--outline);
		box-shadow: var(--shadow);
		background: var(--dots), var(--green);
		color: var(--on-green);
		font-size: 0.9rem;

		.eyebrow {
			color: var(--on-green-soft);
		}

		b {
			color: var(--yellow);
		}
	}

	code {
		align-self: stretch;
		padding: 0.7rem 0.9rem;
		border-radius: var(--radius-small);
		background-color: var(--ink);
		color: var(--yellow);
		font-size: 0.95rem;
		word-break: break-all;
		user-select: all;
	}

	.close {
		padding: 0.5rem 1.1rem;
		border-radius: 999px;
		box-shadow: inset 0 0 0 2px var(--on-green-soft);
		color: inherit;
		font-weight: 800;
	}

	.add {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: 0.8rem;
		margin-bottom: 1rem;
		padding: 1.2rem 1.3rem;

		label {
			flex: 1 1 14rem;
			display: flex;
			flex-direction: column;
			gap: 0.35rem;
		}
	}

	.error {
		margin-bottom: 1rem;
	}

	ul {
		list-style: none;
		display: grid;
		gap: 0.6rem;
	}

	.screen {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.6rem 1rem;
		padding: 1rem 1.2rem;
	}

	.who {
		flex: 1 1 14rem;
		display: flex;
		flex-direction: column;

		b {
			font-size: 1.1rem;
			font-weight: 800;
		}

		span {
			font-size: 0.85rem;
		}
	}

	.actions {
		display: flex;
		gap: 0.4rem;
	}
</style>
