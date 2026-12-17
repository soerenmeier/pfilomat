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
	/* round pills with an ink outline and a hard shadow, like the board */
	.btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 0.5rem;
		min-height: 2.9rem;
		padding: 0.6rem 1.4rem;
		border-radius: 999px;
		border: var(--outline);
		box-shadow: var(--shadow-small);
		font-size: 1rem;
		font-weight: 800;
		text-decoration: none;
		white-space: nowrap;
		transition:
			transform 0.08s ease,
			box-shadow 0.08s ease,
			opacity 0.15s ease;

		&:active:not(:disabled) {
			transform: translate(2px, 2px);
			box-shadow: 1px 1px 0 var(--ink);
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
		background-color: var(--green);
		color: var(--on-green);
	}

	.outline {
		background-color: var(--card);
		color: var(--ink);

		&:hover:not(:disabled) {
			background-color: var(--yellow-soft);
		}
	}

	.danger {
		background-color: var(--red);
		color: #fff;
	}
</style>
