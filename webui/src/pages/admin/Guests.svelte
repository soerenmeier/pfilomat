<script module lang="ts">
	import { guests, users } from '@/api/admin';

	export async function loadProps() {
		const [list, userList] = await Promise.all([guests(), users()]);
		return { list, users: userList };
	}
</script>

<script lang="ts">
	import {
		emptyUser,
		guestToUser,
		mergeGuest,
		type Guest,
	} from '@/api/admin';
	import type { User } from '@/api/auth';
	import { message } from '@/api/lib';
	import AdminTabs from '@/components/AdminTabs.svelte';
	import Avatar from '@/components/Avatar.svelte';
	import Button from '@/components/Button.svelte';
	import NewUserFields from '@/components/NewUserFields.svelte';
	import { ago } from '@/lib/format';
	import { suggestUsername } from '@/lib/username';

	type Props = {
		list: Guest[];
		users: User[];
	};

	const { list, users: userList }: Props = $props();

	// svelte-ignore state_referenced_locally
	let all = $state<Guest[]>(list);
	// svelte-ignore state_referenced_locally
	let allUsers = $state<User[]>(userList);

	/** what was done last, shown above the list */
	let done = $state<string | null>(null);

	/** the open action of one guest */
	let open = $state<{ id: string; action: 'user' | 'merge' } | null>(null);
	let error = $state<string | null>(null);
	let saving = $state(false);

	// ---- turn into a user
	let newUser = $state(emptyUser());

	// ---- give to a user
	let userId = $state<number | null>(null);
	let confirming = $state(false);

	const games = (n: number) => `${n} ${n === 1 ? 'match' : 'matches'}`;

	function start(g: Guest, action: 'user' | 'merge') {
		open = { id: g.id, action };
		error = null;
		done = null;
		confirming = false;
		if (action === 'user') {
			newUser = {
				...emptyUser(),
				name: g.name,
				username: suggestUsername(g.name),
			};
		} else {
			userId = null;
		}
	}

	function close() {
		open = null;
		error = null;
		confirming = false;
	}

	async function toUser(e: SubmitEvent, g: Guest) {
		e.preventDefault();
		if (saving) return;
		saving = true;
		error = null;
		try {
			const res = await guestToUser(g.id, newUser);
			all = all.filter(o => o.id !== g.id);
			allUsers = [...allUsers, res.user].sort((a, b) =>
				a.name.localeCompare(b.name),
			);
			done = `${res.user.name} is a user now (@${res.user.username}), ${games(res.matches)} taken over.`;
			open = null;
		} catch (e) {
			error = message(e);
		}
		saving = false;
	}

	async function merge(e: SubmitEvent, g: Guest) {
		e.preventDefault();
		if (saving || userId === null) return;
		if (!confirming) {
			confirming = true;
			return;
		}
		saving = true;
		error = null;
		try {
			const res = await mergeGuest(g.id, userId);
			const user = allUsers.find(u => u.id === userId);
			all = all.filter(o => o.id !== g.id);
			done = `${games(res.matches)} of ${g.name} belong to ${user?.name ?? 'the user'} now.`;
			open = null;
		} catch (e) {
			error = message(e);
			confirming = false;
		}
		saving = false;
	}

	const chosen = $derived(allUsers.find(u => u.id === userId) ?? null);
</script>

<AdminTabs active="guests" />

<p class="intro muted">
	The Surface adds guests without a login. A guest who plays more often can
	become a user here, or their matches go to a user who played as a guest.
</p>

{#if done}
	<p class="done" role="status">{done}</p>
{/if}

<h2>
	Guests <span class="muted n">{all.length}</span>
</h2>

{#if all.length === 0}
	<p class="card empty">No guests.</p>
{:else}
	<ul class="guests">
		{#each all as g (g.id)}
			{@const isOpen = open?.id === g.id}
			<li class="card guest">
				<div class="row">
					<a href="/players/g{encodeURIComponent(g.id)}" class="who">
						<Avatar name={g.name} size={3} />
						<span class="text">
							<b>{g.name}</b>
							<span class="muted">
								{games(g.matches)} · added {ago(g.createdAt)}
							</span>
						</span>
					</a>
					{#if !isOpen}
						<div class="actions">
							<Button
								size="small"
								onclick={() => start(g, 'user')}
							>
								Make a user
							</Button>
							<Button
								variant="outline"
								size="small"
								onclick={() => start(g, 'merge')}
								disabled={allUsers.length === 0}
							>
								Give to a user
							</Button>
						</div>
					{/if}
				</div>

				{#if isOpen && open?.action === 'user'}
					<form class="panel" onsubmit={e => toUser(e, g)}>
						<h3>Make a user</h3>
						<p class="muted hint">
							{g.name} gets a login, all {games(g.matches)} come along.
						</p>
						<NewUserFields bind:user={newUser} />
						{#if error}
							<p class="error" role="alert">{error}</p>
						{/if}
						<div class="buttons">
							<Button
								type="submit"
								size="small"
								disabled={saving}
							>
								Add the user
							</Button>
							<Button
								variant="outline"
								size="small"
								onclick={close}
							>
								Cancel
							</Button>
						</div>
					</form>
				{:else if isOpen && open?.action === 'merge'}
					<form class="panel" onsubmit={e => merge(e, g)}>
						<h3>Give to a user</h3>
						<p class="muted hint">
							When {g.name} is really a user: the matches go to them,
							the guest disappears.
						</p>
						<label>
							<span class="eyebrow">User</span>
							<select
								bind:value={userId}
								required
								disabled={confirming}
								onchange={() => (error = null)}
							>
								<option value={null} disabled>
									Choose a user …
								</option>
								{#each allUsers as u (u.id)}
									<option value={u.id}>
										{u.name} (@{u.username})
									</option>
								{/each}
							</select>
						</label>
						{#if confirming && chosen}
							<p class="confirm" role="alert">
								All {games(g.matches)} of {g.name} then belong to
								{chosen.name}. This can't be undone.
							</p>
						{/if}
						{#if error}
							<p class="error" role="alert">{error}</p>
						{/if}
						<div class="buttons">
							{#if confirming}
								<Button
									type="submit"
									variant="danger"
									size="small"
									disabled={saving}
								>
									Yes, give them
								</Button>
								<Button
									variant="outline"
									size="small"
									onclick={() => (confirming = false)}
								>
									Back
								</Button>
							{:else}
								<Button
									type="submit"
									size="small"
									disabled={userId === null}
								>
									Give
								</Button>
								<Button
									variant="outline"
									size="small"
									onclick={close}
								>
									Cancel
								</Button>
							{/if}
						</div>
					</form>
				{/if}
			</li>
		{/each}
	</ul>
{/if}

<style lang="scss">
	.intro {
		max-width: 40rem;
		margin-bottom: 1.2rem;
		font-size: 0.9rem;
	}

	.done {
		margin-bottom: 1rem;
		padding: 0.7rem 1rem;
		border-radius: var(--radius-small);
		background-color: var(--green-tint);
		font-weight: 700;
	}

	h2 {
		margin-bottom: 0.8rem;
	}

	.empty {
		padding: 1.2rem 1.4rem;
	}

	.guests {
		list-style: none;
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: 0.6rem;
	}

	.guest {
		padding: 0.9rem 1rem 1rem;
	}

	.row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.8rem 1rem;
	}

	.who {
		flex: 1 1 14rem;
		display: flex;
		align-items: center;
		gap: 0.8rem;
		min-width: 0;
		text-decoration: none;

		&:hover b {
			text-decoration: underline;
		}
	}

	.text {
		display: flex;
		flex-direction: column;
		min-width: 0;

		b {
			font-size: 1.1rem;
			font-weight: 800;
		}

		span {
			font-size: 0.85rem;
		}
	}

	.actions,
	.buttons {
		display: flex;
		flex-wrap: wrap;
		gap: 0.4rem;
	}

	.panel {
		display: flex;
		flex-direction: column;
		gap: 0.8rem;
		margin-top: 1rem;
		padding-top: 1rem;
		border-top: 2px solid var(--line);

		h3 {
			font-size: 1.1rem;
		}
	}

	.hint {
		margin-top: -0.4rem;
		font-size: 0.85rem;
	}

	label {
		display: flex;
		flex-direction: column;
		gap: 0.35rem;
		max-width: 28rem;
	}

	.confirm {
		padding: 0.6rem 0.9rem;
		border-radius: var(--radius-small);
		background-color: var(--yellow-soft);
		font-weight: 700;
	}
</style>
