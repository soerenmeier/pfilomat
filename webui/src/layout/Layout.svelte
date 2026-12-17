<script lang="ts">
	import logo from '@/assets/logo.png';
	import type { Snippet } from 'svelte';
	import Avatar from '@/components/Avatar.svelte';
	import { getSession } from '@/lib/Session.svelte';
	import { getRouter } from '@/main';

	const { children }: { children: Snippet } = $props();

	const session = getSession();
	const router = getRouter();
	const request = router.currentRequest;

	const path = $derived($request?.url.pathname ?? '/');

	const links = $derived([
		{
			href: '/',
			label: 'Overview',
			active: path === '/' || path.startsWith('/players'),
		},
		{
			href: '/matches',
			label: 'Matches',
			active: path.startsWith('/matches'),
		},
		{ href: '/profile', label: 'Profile', active: path === '/profile' },
		...(session.user?.isAdmin
			? [
					{
						href: '/admin',
						label: 'Admin',
						active: path.startsWith('/admin'),
					},
				]
			: []),
	]);

	/** to the login even when the server can't be reached, the token is
	 * gone here either way */
	async function logout() {
		try {
			await session.logout();
		} catch (e) {
			console.error('logout', e);
		} finally {
			router.open('/login');
		}
	}
</script>

<header class="resp-content">
	<a href="/" class="logo">
		<img class="mark" src={logo} alt="" />
		<span class="word">Pfilomat</span>
	</a>

	{#if session.user}
		<nav aria-label="Main menu">
			{#each links as l (l.href)}
				<a
					href={l.href}
					class:active={l.active}
					aria-current={l.active ? 'page' : undefined}
				>
					{l.label}
				</a>
			{/each}
		</nav>

		<div class="me">
			<a href="/profile" class="me-face" title={session.user.name}>
				<Avatar
					name={session.user.name}
					userId={session.user.id}
					avatar={session.user.avatar}
					size={2.2}
				/>
			</a>
			<button type="button" class="logout" onclick={logout}>
				Log out
			</button>
		</div>
	{/if}
</header>

<main class="resp-content">
	{@render children()}
</main>

<style lang="scss">
	header {
		display: grid;
		grid-template-columns: 1fr auto;
		grid-template-areas:
			'logo me'
			'nav nav';
		align-items: center;
		gap: 0.8rem 1rem;
		padding-top: 1rem;
		padding-bottom: 1.5rem;

		@media (min-width: 48rem) {
			grid-template-columns: auto 1fr auto;
			grid-template-areas: 'logo nav me';
			padding-top: 1.5rem;
			padding-bottom: 2rem;
		}
	}

	.logo {
		grid-area: logo;
		display: flex;
		align-items: center;
		gap: 0.55rem;
		text-decoration: none;
	}

	/* the Pfilomat can from the poster */
	.mark {
		height: 2.6rem;
		width: auto;
	}

	/* comic lettering like the title on the board */
	.word {
		font-family: 'Bangers', sans-serif;
		font-size: 2.1rem;
		letter-spacing: 0.03em;
		text-transform: uppercase;
		line-height: 1;
		color: var(--yellow);
		-webkit-text-stroke: 4px var(--ink);
		paint-order: stroke fill;
		text-shadow: 2px 2px 0 var(--ink);
	}

	nav {
		grid-area: nav;
		display: flex;
		gap: 0.3rem;
		overflow-x: auto;
		scrollbar-width: none;
		/* the scrolling cuts off what sticks out: room for the hard shadow
		   of the active tab */
		padding: 0 4px 4px 0;
		margin-bottom: -4px;

		@media (min-width: 48rem) {
			justify-content: center;
		}

		a {
			flex: none;
			padding: 0.5rem 0.95rem;
			border-radius: 999px;
			font-weight: 800;
			text-decoration: none;
			color: var(--ink-soft);

			&:hover {
				color: var(--ink);
			}

			&.active {
				background-color: var(--yellow);
				color: var(--ink);
				border: var(--outline);
				box-shadow: var(--shadow-small);
				padding: calc(0.5rem - 3px) calc(0.95rem - 3px);
			}
		}
	}

	.me {
		grid-area: me;
		display: flex;
		align-items: center;
		gap: 0.5rem;
	}

	.me-face {
		display: flex;
		border-radius: 50%;
	}

	.logout {
		padding: 0.45rem 0.9rem;
		border-radius: 999px;
		border: var(--outline);
		box-shadow: var(--shadow-small);
		background-color: var(--card);
		font-size: 0.85rem;
		font-weight: 800;
	}

	main {
		flex: 1;
		padding-bottom: 4rem;
	}
</style>
