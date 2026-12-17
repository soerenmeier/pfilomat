<script lang="ts">
	type Tab = 'users' | 'guests' | 'devices';

	const { active }: { active: Tab } = $props();

	const tabs: { id: Tab; href: string; label: string }[] = [
		{ id: 'users', href: '/admin', label: 'Users' },
		{ id: 'guests', href: '/admin/guests', label: 'Guests' },
		{ id: 'devices', href: '/admin/devices', label: 'Devices' },
	];
</script>

<p class="eyebrow">Admins only</p>
<h1>Admin</h1>

<nav aria-label="Admin">
	{#each tabs as t (t.id)}
		<a
			href={t.href}
			class:on={active === t.id}
			aria-current={active === t.id ? 'page' : undefined}
		>
			{t.label}
		</a>
	{/each}
</nav>

<style lang="scss">
	h1 {
		margin: 0.2rem 0 1rem;
	}

	nav {
		display: inline-flex;
		margin-bottom: 1.2rem;
		padding: 0.25rem;
		border-radius: 999px;
		background-color: var(--card);
		border: var(--outline);
		box-shadow: var(--shadow-small);
	}

	a {
		padding: 0.45rem 1.1rem;
		border-radius: 999px;
		font-weight: 800;
		text-decoration: none;
		color: var(--ink-soft);

		&:hover {
			color: var(--ink);
		}

		&.on {
			background-color: var(--yellow);
			color: var(--ink);
		}
	}
</style>
