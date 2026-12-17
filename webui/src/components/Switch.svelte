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

<!-- a checkbox that looks like a switch -->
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
		border: var(--outline);
		transition:
			background-color 0.15s,
			box-shadow 0.15s;
	}

	.knob {
		position: absolute;
		top: 0.15rem;
		left: 0.15rem;
		width: 1.2rem;
		height: 1.2rem;
		border-radius: 50%;
		background-color: var(--card);
		border: 2px solid var(--ink);
		transition:
			transform 0.15s ease,
			background-color 0.15s;
	}

	input:checked + .track {
		background-color: var(--green);

		.knob {
			transform: translateX(1.3rem);
			background-color: var(--yellow);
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
