<script module lang="ts">
	import { users } from '@/api/admin';

	export async function loadProps() {
		return { list: await users() };
	}
</script>

<script lang="ts">
	import {
		createUser,
		emptyUser,
		removeUser,
		updateUser,
		uploadUserAvatar,
	} from '@/api/admin';
	import type { User } from '@/api/auth';
	import { message } from '@/api/lib';
	import AdminTabs from '@/components/AdminTabs.svelte';
	import AvatarUpload from '@/components/AvatarUpload.svelte';
	import Button from '@/components/Button.svelte';
	import NewUserFields from '@/components/NewUserFields.svelte';
	import Switch from '@/components/Switch.svelte';
	import { getSession } from '@/lib/Session.svelte';

	const { list }: { list: User[] } = $props();

	const session = getSession();

	// svelte-ignore state_referenced_locally
	let all = $state<User[]>(list);

	function replace(u: User) {
		all = all.map(o => (o.id === u.id ? u : o));
		// the own portrait or name in the header
		if (session.user?.id === u.id) session.user = u;
	}

	// ---- new user
	let creating = $state(false);
	let newUser = $state(emptyUser());
	let createError = $state<string | null>(null);
	let saving = $state(false);

	async function create(e: SubmitEvent) {
		e.preventDefault();
		if (saving) return;
		saving = true;
		createError = null;
		try {
			const u = await createUser(newUser);
			all = [...all, u].sort((a, b) => a.name.localeCompare(b.name));
			newUser = emptyUser();
			creating = false;
		} catch (e) {
			createError = message(e);
		}
		saving = false;
	}

	// ---- editing
	let editing = $state<number | null>(null);
	let editName = $state('');
	let editPassword = $state('');
	let editAdmin = $state(false);
	let editError = $state<string | null>(null);

	// deleting needs a second click
	let confirming = $state(false);

	function edit(u: User) {
		editing = u.id;
		confirming = false;
		editName = u.name;
		editPassword = '';
		editAdmin = u.isAdmin;
		editError = null;
	}

	async function save(e: SubmitEvent, u: User) {
		e.preventDefault();
		if (saving) return;
		saving = true;
		editError = null;
		try {
			const change: {
				name?: string;
				password?: string;
				isAdmin?: boolean;
			} = {};
			if (editName !== u.name) change.name = editName;
			if (editPassword) change.password = editPassword;
			if (editAdmin !== u.isAdmin) change.isAdmin = editAdmin;
			replace(await updateUser(u.id, change));
			editing = null;
		} catch (e) {
			editError = message(e);
		}
		saving = false;
	}

	async function remove(u: User) {
		if (!confirming) {
			confirming = true;
			return;
		}
		if (saving) return;
		saving = true;
		editError = null;
		try {
			await removeUser(u.id);
			all = all.filter(o => o.id !== u.id);
			editing = null;
		} catch (e) {
			editError = message(e);
			confirming = false;
		}
		saving = false;
	}
</script>

<AdminTabs active="users" />

<div class="bar">
	<h2>
		Benutzer <span class="muted n">{all.length}</span>
	</h2>
	{#if !creating}
		<Button variant="primary" onclick={() => (creating = true)}>
			Neuer Benutzer
		</Button>
	{/if}
</div>

{#if creating}
	<form class="card block" onsubmit={create}>
		<h3>Neuer Benutzer</h3>
		<NewUserFields bind:user={newUser} />
		{#if createError}
			<p class="error" role="alert">{createError}</p>
		{/if}
		<div class="actions">
			<Button type="submit" disabled={saving}>Anlegen</Button>
			<Button variant="outline" onclick={() => (creating = false)}>
				Abbrechen
			</Button>
		</div>
	</form>
{/if}

<ul class="users">
	{#each all as u (u.id)}
		<li class="card user">
			<div class="row">
				<AvatarUpload
					user={u}
					upload={image => uploadUserAvatar(u.id, image)}
					onuploaded={replace}
					size={3.6}
				/>
				<div class="who">
					<b>{u.name}</b>
					<span class="sub">
						<span class="muted">@{u.username}</span>
						{#if u.isAdmin}
							<span class="badge">Admin</span>
						{/if}
					</span>
				</div>
				{#if editing !== u.id}
					<Button
						variant="outline"
						size="small"
						onclick={() => edit(u)}
					>
						Bearbeiten
					</Button>
				{/if}
			</div>

			{#if editing === u.id}
				<form class="edit" onsubmit={e => save(e, u)}>
					<div class="fields">
						<label>
							<span class="eyebrow">Name</span>
							<input
								bind:value={editName}
								maxlength="40"
								required
							/>
						</label>
						<label>
							<span class="eyebrow">Neues Passwort</span>
							<input
								type="password"
								bind:value={editPassword}
								minlength="8"
								maxlength="72"
								autocomplete="new-password"
								placeholder="leer lassen = bleibt"
							/>
						</label>
					</div>
					<Switch
						bind:checked={editAdmin}
						hint="Darf Benutzer, Gäste und Geräte verwalten"
					>
						Admin
					</Switch>
					{#if editPassword}
						<p class="muted hint">
							Ein neues Passwort meldet {u.name} überall ab.
						</p>
					{/if}
					{#if editError}
						<p class="error" role="alert">{editError}</p>
					{/if}
					<div class="actions">
						<Button type="submit" size="small" disabled={saving}>
							Speichern
						</Button>
						<Button
							variant="outline"
							size="small"
							onclick={() => (editing = null)}
						>
							Abbrechen
						</Button>
						{#if session.user?.id !== u.id}
							<span class="spacer"></span>
							<Button
								variant={confirming ? 'danger' : 'outline'}
								size="small"
								disabled={saving}
								onclick={() => remove(u)}
							>
								{confirming
									? `${u.name} wirklich löschen?`
									: 'Löschen'}
							</Button>
						{/if}
					</div>
					{#if confirming}
						<p class="muted hint">
							Geht nur, wenn {u.name} noch nie mitgespielt hat.
						</p>
					{/if}
				</form>
			{/if}
		</li>
	{/each}
</ul>

<style lang="scss">
	.bar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 1rem;
		margin-bottom: 0.9rem;
	}

	.block {
		display: flex;
		flex-direction: column;
		gap: 0.9rem;
		margin-bottom: 1rem;
		padding: 1.3rem;
	}

	.fields {
		display: grid;
		gap: 0.8rem;

		@media (min-width: 48rem) {
			grid-template-columns: repeat(auto-fit, minmax(12rem, 1fr));
		}
	}

	label {
		display: flex;
		flex-direction: column;
		gap: 0.35rem;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
	}

	/* deleting sits apart from saving */
	.spacer {
		flex: 1;
	}

	.users {
		list-style: none;
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: 0.6rem;
	}

	.user {
		padding: 0.9rem 1rem 1.1rem;
	}

	.row {
		display: flex;
		align-items: center;
		gap: 0.9rem;
	}

	.who {
		flex: 1;
		display: flex;
		flex-direction: column;
		min-width: 0;

		b {
			font-size: 1.1rem;
			font-weight: 800;
		}

		b {
			overflow-wrap: anywhere;
		}

		.sub {
			display: flex;
			flex-wrap: wrap;
			align-items: center;
			gap: 0.2rem 0.5rem;
			font-size: 0.85rem;
		}

		.muted {
			overflow: hidden;
			text-overflow: ellipsis;
			white-space: nowrap;
		}
	}

	.badge {
		padding: 0.15rem 0.6rem;
		border-radius: 999px;
		background-color: var(--yellow);
		font-size: 0.65rem;
		font-weight: 800;
		letter-spacing: 0.15em;
		text-transform: uppercase;
	}

	.edit {
		display: flex;
		flex-direction: column;
		gap: 0.8rem;
		margin-top: 1rem;
		padding-top: 1rem;
		border-top: 2px solid var(--line);
	}

	.hint {
		font-size: 0.85rem;
	}
</style>
