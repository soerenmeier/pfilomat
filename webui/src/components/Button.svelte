<script lang="ts">
	import type { Snippet } from 'svelte';

	type Props = {
		href?: string;
		onclick?: (e: MouseEvent) => void;
		type?: 'button' | 'submit';
		variant?: 'primary' | 'dark' | 'outline' | 'danger';
		size?: 'small' | 'normal' | 'big';
		disabled?: boolean;
		title?: string;
		children: Snippet;
	};

	const {
		href,
		onclick,
		type = 'button',
		variant = 'dark',
		size = 'normal',
		disabled = false,
		title,
		children,
	}: Props = $props();
</script>

{#if href}
	<a {href} class="btn {variant} {size}" {title}>
		{@render children()}
	</a>
{:else}
	<button {type} class="btn {variant} {size}" {onclick} {disabled} {title}>
		{@render children()}
	</button>
{/if}

<style lang="scss">
	/* round pills like the buttons on the device */
	.btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 0.5rem;
		min-height: 2.9rem;
		padding: 0.6rem 1.4rem;
		border-radius: 999px;
		font-size: 1rem;
		font-weight: 800;
		text-decoration: none;
		white-space: nowrap;
		transition:
			transform 0.08s ease,
			opacity 0.15s ease;

		&:active:not(:disabled) {
			transform: scale(0.97);
		}

		&:disabled {
			opacity: 0.35;
			cursor: default;
		}
	}

	.small {
		min-height: 2.2rem;
		padding: 0.3rem 0.95rem;
		font-size: 0.9rem;
	}

	.big {
		width: 100%;
		min-height: 3.6rem;
		font-size: 1.2rem;
	}

	.primary {
		background-color: var(--yellow);
		color: var(--ink);
	}

	.dark {
		background-color: var(--ink);
		color: var(--on-ink);
	}

	.outline {
		box-shadow: inset 0 0 0 2px var(--ink-faint);
		color: var(--ink);

		&:hover:not(:disabled) {
			box-shadow: inset 0 0 0 2px var(--ink);
		}
	}

	.danger {
		background-color: var(--red);
		color: #fff;
	}
</style>
