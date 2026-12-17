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
			label: 'Übersicht',
			active: path === '/' || path.startsWith('/spieler'),
		},
		{
			href: '/spiele',
			label: 'Spiele',
			active: path.startsWith('/spiel') && !path.startsWith('/spieler'),
		},
		{ href: '/profil', label: 'Profil', active: path === '/profil' },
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
		<nav aria-label="Hauptmenü">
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
			<a href="/profil" class="me-face" title={session.user.name}>
				<Avatar
					name={session.user.name}
					userId={session.user.id}
					avatar={session.user.avatar}
					size={2.2}
				/>
			</a>
			<button type="button" class="logout" onclick={logout}>
				Abmelden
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

	.word {
		font-size: 1.8rem;
		font-weight: 900;
		font-stretch: 62%;
		letter-spacing: 0.01em;
		text-transform: uppercase;
		line-height: 1;
	}

	nav {
		grid-area: nav;
		display: flex;
		gap: 0.3rem;
		overflow-x: auto;
		scrollbar-width: none;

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
				background-color: var(--ink);
				color: var(--on-ink);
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
		box-shadow: inset 0 0 0 2px var(--ink-faint);
		font-size: 0.85rem;
		font-weight: 700;
	}

	main {
		flex: 1;
		padding-bottom: 4rem;
	}
</style>
