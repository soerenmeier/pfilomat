<script lang="ts">
	import { changePassword, uploadAvatar } from '@/api/auth';
	import { message } from '@/api/lib';
	import AvatarUpload from '@/components/AvatarUpload.svelte';
	import Button from '@/components/Button.svelte';
	import { getSession } from '@/lib/Session.svelte';

	const session = getSession();

	let old = $state('');
	let nw = $state('');
	let repeat = $state('');
	let error = $state<string | null>(null);
	let done = $state(false);
	let loading = $state(false);

	async function onsubmit(e: SubmitEvent) {
		e.preventDefault();
		if (loading) return;
		error = null;
		done = false;
		if (nw !== repeat) {
			error = 'Die neuen Passwörter sind nicht gleich';
			return;
		}
		loading = true;
		try {
			// ends the other sessions, this one stays
			await changePassword(old, nw);
			old = nw = repeat = '';
			done = true;
		} catch (e) {
			error = message(e);
		}
		loading = false;
	}
</script>

<!-- the user is gone for a moment while logging out -->
{#if session.user}
	{@const user = session.user}
	<p class="eyebrow">@{user.username}</p>
	<h1>Profil</h1>

	<div class="grid">
		<section class="card block portrait">
			<h2>Porträt</h2>
			<AvatarUpload
				{user}
				upload={uploadAvatar}
				onuploaded={u => (session.user = u)}
				size={8}
			/>
			<p class="muted hint">
				Wird auf dem Surface und hier gezeigt. Das Bild wird quadratisch
				zugeschnitten.
			</p>
		</section>

		<section class="card block">
			<h2>Passwort ändern</h2>
			<form {onsubmit}>
				<input
					type="text"
					class="sr-only"
					autocomplete="username"
					value={user.username}
					readonly
					tabindex="-1"
				/>
				<label>
					<span class="eyebrow">Altes Passwort</span>
					<input
						type="password"
						bind:value={old}
						autocomplete="current-password"
						required
					/>
				</label>
				<label>
					<span class="eyebrow">Neues Passwort</span>
					<input
						type="password"
						bind:value={nw}
						autocomplete="new-password"
						minlength="8"
						maxlength="72"
						required
					/>
				</label>
				<label>
					<span class="eyebrow">Neues Passwort wiederholen</span>
					<input
						type="password"
						bind:value={repeat}
						autocomplete="new-password"
						required
					/>
				</label>
				<p class="muted hint">
					Mindestens 8 Zeichen. Andere Geräte werden abgemeldet.
				</p>

				{#if error}
					<p class="error" role="alert">{error}</p>
				{/if}
				{#if done}
					<p class="ok" role="status">Das Passwort ist geändert.</p>
				{/if}

				<Button type="submit" disabled={loading}>
					Passwort ändern
				</Button>
			</form>
		</section>
	</div>
{/if}

<style lang="scss">
	h1 {
		margin: 0.2rem 0 1.2rem;
	}

	.grid {
		display: grid;
		gap: 1rem;

		@media (min-width: 48rem) {
			grid-template-columns: 1fr 1.4fr;
			align-items: start;
		}
	}

	.block {
		padding: 1.3rem 1.3rem 1.4rem;

		h2 {
			margin-bottom: 1rem;
		}
	}

	.portrait {
		display: flex;
		flex-direction: column;
		align-items: center;
		text-align: center;

		h2 {
			align-self: flex-start;
		}
	}

	.hint {
		margin-top: 0.4rem;
		font-size: 0.85rem;
	}

	form {
		display: flex;
		flex-direction: column;
		gap: 0.9rem;
		align-items: stretch;
	}

	label {
		display: flex;
		flex-direction: column;
		gap: 0.35rem;
	}

	.ok {
		padding: 0.6rem 0.9rem;
		border-radius: var(--radius-small);
		background-color: var(--green-tint);
		font-weight: 700;
	}
</style>
