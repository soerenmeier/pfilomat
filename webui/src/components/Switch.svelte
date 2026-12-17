<script lang="ts">
	import type { Snippet } from 'svelte';

	type Props = {
		checked: boolean;
		disabled?: boolean;
		/** the label, the whole row toggles */
		children: Snippet;
		/** smaller text below the label */
		hint?: string;
	};

	let {
		checked = $bindable(false),
		disabled = false,
		children,
		hint,
	}: Props = $props();
</script>

<!-- a checkbox that looks like the switches on a can machine -->
<label class="switch" class:disabled>
	<input type="checkbox" role="switch" bind:checked {disabled} />
	<span class="track" aria-hidden="true"><span class="knob"></span></span>
	<span class="text">
		<span class="label">{@render children()}</span>
		{#if hint}
			<small>{hint}</small>
		{/if}
	</span>
</label>

<style lang="scss">
	.switch {
		position: relative;
		display: inline-flex;
		align-items: center;
		gap: 0.75rem;
		cursor: pointer;
		user-select: none;

		&.disabled {
			opacity: 0.45;
			cursor: default;
		}
	}

	/* the real checkbox stays for keyboard and screen readers */
	input {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		margin: 0;
		opacity: 0;
		cursor: inherit;
	}

	.track {
		flex: none;
		position: relative;
		width: 3.2rem;
		height: 1.9rem;
		border-radius: 999px;
		background-color: var(--paper-2);
		box-shadow: inset 0 0 0 2px var(--ink-faint);
		transition:
			background-color 0.15s,
			box-shadow 0.15s;
	}

	.knob {
		position: absolute;
		top: 0.25rem;
		left: 0.25rem;
		width: 1.4rem;
		height: 1.4rem;
		border-radius: 50%;
		background-color: var(--card);
		box-shadow:
			0 0 0 2px var(--ink-faint),
			0 2px 4px rgba(19, 48, 28, 0.2);
		transition:
			transform 0.15s ease,
			background-color 0.15s;
	}

	input:checked + .track {
		background-color: var(--ink);
		box-shadow: none;

		.knob {
			transform: translateX(1.3rem);
			background-color: var(--yellow);
			box-shadow: none;
		}
	}

	input:focus-visible + .track {
		outline: 3px solid var(--yellow);
		outline-offset: 2px;
	}

	.text {
		display: flex;
		flex-direction: column;
	}

	.label {
		font-weight: 700;
	}

	small {
		font-size: 0.8rem;
		color: var(--ink-soft);
	}
</style>
