<script lang="ts">
	import type { User } from '@/api/auth';
	import { message } from '@/api/lib';
	import { squareJpeg } from '@/lib/image';
	import Avatar from './Avatar.svelte';

	type Props = {
		user: User;
		/** sends the picture, returns the changed user */
		upload: (image: Blob) => Promise<User>;
		onuploaded: (user: User) => void;
		/** in rem */
		size?: number;
	};

	const { user, upload, onuploaded, size = 6 }: Props = $props();

	let loading = $state(false);
	let error = $state<string | null>(null);
	let input: HTMLInputElement;

	async function onchange() {
		const file = input.files?.[0];
		input.value = '';
		if (!file || loading) return;
		loading = true;
		error = null;
		try {
			const image = await squareJpeg(file);
			onuploaded(await upload(image));
		} catch (e) {
			error = message(e);
		}
		loading = false;
	}
</script>

<div class="upload">
	<button
		type="button"
		class="pick"
		onclick={() => input.click()}
		disabled={loading}
		aria-label="Change the portrait of {user.name}"
	>
		<Avatar name={user.name} userId={user.id} avatar={user.avatar} {size} />
		<span class="badge">
			{loading ? '…' : user.avatar ? 'Change' : 'Photo'}
		</span>
	</button>
	<input
		bind:this={input}
		type="file"
		accept="image/jpeg,image/png,image/webp,image/*"
		class="sr-only"
		tabindex="-1"
		{onchange}
	/>
	{#if error}
		<p class="error" role="alert">{error}</p>
	{/if}
</div>

<style lang="scss">
	.upload {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 0.6rem;
	}

	.pick {
		position: relative;
		display: flex;
		border-radius: 50%;

		&:disabled {
			opacity: 0.6;
		}
	}

	.badge {
		position: absolute;
		left: 50%;
		bottom: -0.4rem;
		transform: translateX(-50%);
		padding: 0.15rem 0.6rem;
		border-radius: 999px;
		background-color: var(--yellow);
		font-size: 0.7rem;
		font-weight: 800;
		letter-spacing: 0.1em;
		text-transform: uppercase;
		white-space: nowrap;
	}

	.error {
		font-size: 0.85rem;
	}
</style>
