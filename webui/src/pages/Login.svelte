<script lang="ts">
	import { message } from '@/api/lib';
	import Button from '@/components/Button.svelte';
	import { getSession } from '@/lib/Session.svelte';
	import { getRouter } from '@/main';

	const session = getSession();
	const router = getRouter();

	let username = $state('');
	let password = $state('');
	let error = $state<string | null>(null);
	let loading = $state(false);

	async function onsubmit(e: SubmitEvent) {
		e.preventDefault();
		if (loading) return;
		loading = true;
		error = null;
		try {
			await session.login(username, password);
			router.open('/');
		} catch (e) {
			error = message(e);
		}
		loading = false;
	}
</script>

<div class="login card">
	<p class="eyebrow">Darts-Statistik</p>
	<h1>Anmelden</h1>

	<form {onsubmit}>
		<label>
			<span class="eyebrow">Benutzername</span>
			<input
				type="text"
				bind:value={username}
				autocapitalize="none"
				spellcheck="false"
				autocomplete="username"
				required
			/>
		</label>
		<label>
			<span class="eyebrow">Passwort</span>
			<input
				type="password"
				bind:value={password}
				autocomplete="current-password"
				required
			/>
		</label>

		{#if error}
			<p class="error" role="alert">{error}</p>
		{/if}

		<Button type="submit" size="big" disabled={loading}>Los</Button>
	</form>
</div>

<style lang="scss">
	.login {
		max-width: 24rem;
		margin: 1rem auto 0;
		padding: 1.8rem 1.5rem 1.6rem;
		border-radius: 2.5rem;

		h1 {
			margin: 0.2rem 0 1.4rem;
		}
	}

	form {
		display: flex;
		flex-direction: column;
		gap: 1rem;
	}

	label {
		display: flex;
		flex-direction: column;
		gap: 0.35rem;
	}
</style>
