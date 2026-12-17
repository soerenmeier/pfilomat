<script lang="ts">
	import type { NewUser } from '@/api/admin';
	import Switch from './Switch.svelte';

	let { user = $bindable() }: { user: NewUser } = $props();
</script>

<!-- the fields of a new user, for a new one and a guest who becomes one -->
<div class="fields">
	<label>
		<span class="eyebrow">Benutzername</span>
		<input
			bind:value={user.username}
			autocapitalize="none"
			spellcheck="false"
			autocomplete="off"
			required
		/>
	</label>
	<label>
		<span class="eyebrow">Name</span>
		<input
			bind:value={user.name}
			maxlength="40"
			autocomplete="off"
			required
		/>
	</label>
	<label>
		<span class="eyebrow">Passwort</span>
		<input
			type="password"
			bind:value={user.password}
			minlength="8"
			maxlength="72"
			autocomplete="new-password"
			required
		/>
	</label>
</div>
<Switch
	bind:checked={user.isAdmin}
	hint="Darf Benutzer, Gäste und Geräte verwalten"
>
	Admin
</Switch>

<style lang="scss">
	.fields {
		display: grid;
		gap: 0.8rem;

		@media (min-width: 48rem) {
			grid-template-columns: repeat(3, 1fr);
		}
	}

	label {
		display: flex;
		flex-direction: column;
		gap: 0.35rem;
	}
</style>
