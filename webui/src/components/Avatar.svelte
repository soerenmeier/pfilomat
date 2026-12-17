<script lang="ts">
	import { avatarUrl } from '@/lib/avatar';
	import { initials } from '@/lib/format';

	type Props = {
		name: string;
		userId?: number | null;
		/** seconds of the last change, null without a portrait */
		avatar?: number | null;
		/** in rem */
		size?: number;
		/** a yellow ring, like the thrower on the board */
		ring?: boolean;
	};

	const {
		name,
		userId = null,
		avatar = null,
		size = 2.75,
		ring = false,
	}: Props = $props();

	let src = $state<string | null>(null);

	$effect(() => {
		src = null;
		if (userId === null || avatar === null) return;
		let current = true;
		avatarUrl(userId, avatar)
			.then(url => {
				if (current) src = url;
			})
			.catch(e => console.error('portrait', e));
		return () => {
			current = false;
		};
	});
</script>

<span
	class="face"
	class:ring
	style:width="{size}rem"
	style:height="{size}rem"
	style:font-size="{size * 0.42}rem"
	aria-hidden="true"
>
	{#if src}
		<img {src} alt="" />
	{:else}
		<span class="initials">{initials(name)}</span>
	{/if}
</span>

<style lang="scss">
	.face {
		display: inline-grid;
		place-items: center;
		flex: none;
		border-radius: 50%;
		overflow: hidden;
		background-color: var(--green);
		color: var(--on-green);
		border: 2px solid var(--ink);
	}

	.ring {
		border-width: 3px;
		box-shadow: 0 0 0 0.25rem var(--yellow);
	}

	img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		display: block;
	}

	.initials {
		font-family: 'Bangers', sans-serif;
		font-size: 1.15em;
		letter-spacing: 0.02em;
		line-height: 1;
	}
</style>
