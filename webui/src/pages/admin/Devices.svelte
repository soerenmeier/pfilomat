<script module lang="ts">
	import { devices, screens } from '@/api/admin';

	export async function loadProps() {
		const [list, screenList] = await Promise.all([devices(), screens()]);
		return { list, screenList };
	}
</script>

<script lang="ts">
	import {
		createDevice,
		newDeviceCode,
		removeDevice,
		type Device,
		type Screen,
		type SetupCode,
	} from '@/api/admin';
	import { message } from '@/api/lib';
	import AdminTabs from '@/components/AdminTabs.svelte';
	import Button from '@/components/Button.svelte';
	import Screens from '@/components/Screens.svelte';
	import { ago, formatDate, formatPlainDate, formatTime } from '@/lib/format';

	const { list, screenList }: { list: Device[]; screenList: Screen[] } =
		$props();

	// svelte-ignore state_referenced_locally
	let all = $state<Device[]>(list);
	let name = $state('');
	let saving = $state(false);
	let error = $state<string | null>(null);

	/** the setup code just made, only shown this once */
	let created = $state<SetupCode | null>(null);

	/** the device asked to be removed, a second click removes it */
	let confirming = $state<number | null>(null);
	/** the device asked for a new code, a second click makes it */
	let recoding = $state<number | null>(null);

	async function create(e: SubmitEvent) {
		e.preventDefault();
		if (saving) return;
		saving = true;
		error = null;
		try {
			created = await createDevice(name);
			all = [...all, created.device];
			name = '';
		} catch (e) {
			error = message(e);
		}
		saving = false;
	}

	/** the device has to connect again with the new code */
	async function newCode(d: Device) {
		if (saving) return;
		if (recoding !== d.id) {
			recoding = d.id;
			confirming = null;
			return;
		}
		// a double click would make two codes, the first one shown is dead
		saving = true;
		error = null;
		try {
			created = await newDeviceCode(d.id);
			const device = created.device;
			all = all.map(o => (o.id === d.id ? device : o));
		} catch (e) {
			error = message(e);
		}
		recoding = null;
		saving = false;
	}

	/** "123 456", easier to read out */
	const spaced = (code: string) => `${code.slice(0, 3)} ${code.slice(3)}`;
	const until = (secs: number) =>
		`${formatDate(secs * 1000)}, ${formatTime(secs * 1000)}`;

	async function remove(d: Device) {
		if (saving) return;
		if (confirming !== d.id) {
			confirming = d.id;
			recoding = null;
			return;
		}
		saving = true;
		error = null;
		try {
			await removeDevice(d.id);
			all = all.filter(o => o.id !== d.id);
			if (created?.device.id === d.id) created = null;
		} catch (e) {
			error = message(e);
		}
		confirming = null;
		saving = false;
	}
</script>

<AdminTabs active="devices" />

{#if created}
	<section class="key" aria-live="polite">
		<p class="eyebrow">Code for “{created.device.name}”</p>
		<code class="n">{spaced(created.code)}</code>
		<p class="key-text">
			Type these 6 digits into the Pfilomat app on the device. The code
			works <b>once</b>
			and until {until(created.expiresAt)}; it is only shown now. If it is
			lost, choose “New code” at the device.
		</p>
		<div class="key-actions">
			<button
				type="button"
				class="close"
				onclick={() => (created = null)}
			>
				Done
			</button>
		</div>
	</section>
{/if}

<form class="card add" onsubmit={create}>
	<label>
		<span class="eyebrow">New device</span>
		<input
			bind:value={name}
			maxlength="40"
			placeholder="e.g. Surface at the board"
			required
		/>
	</label>
	<Button type="submit" disabled={saving}>Add</Button>
</form>

{#if error}
	<p class="error" role="alert">{error}</p>
{/if}

<h2>
	Devices <span class="muted n">{all.length}</span>
</h2>

{#if all.length === 0}
	<p class="card empty">
		No devices yet. Without a device no matches come in.
	</p>
{:else}
	<ul class="devices">
		{#each all as d (d.id)}
			<li class="card device">
				<div class="who">
					<b>{d.name}</b>
					<span class="muted">
						Last seen: {ago(d.lastSeen)} · added {formatPlainDate(
							d.createdAt * 1000,
						)}
					</span>
					{#if d.codeExpires !== null}
						<span class="muted">
							Code open until {until(d.codeExpires)}
						</span>
					{/if}
				</div>
				<div class="actions">
					{#if recoding === d.id}
						<Button
							variant="danger"
							size="small"
							disabled={saving}
							onclick={() => newCode(d)}
						>
							Connect anew?
						</Button>
						<Button
							variant="outline"
							size="small"
							disabled={saving}
							onclick={() => (recoding = null)}
						>
							No
						</Button>
					{:else if confirming === d.id}
						<Button
							variant="danger"
							size="small"
							disabled={saving}
							onclick={() => remove(d)}
						>
							Really remove?
						</Button>
						<Button
							variant="outline"
							size="small"
							disabled={saving}
							onclick={() => (confirming = null)}
						>
							No
						</Button>
					{:else}
						<Button
							variant="outline"
							size="small"
							title="The device has to connect again with the new code"
							onclick={() => newCode(d)}
						>
							New code
						</Button>
						<Button
							variant="outline"
							size="small"
							onclick={() => remove(d)}
						>
							Remove
						</Button>
					{/if}
				</div>
			</li>
		{/each}
	</ul>
	<p class="muted hint">
		A removed device can't send anything anymore, its matches stay. A new
		code disconnects the device until it types the code.
	</p>
{/if}

<Screens list={screenList} />

<style lang="scss">
	.key {
		display: flex;
		flex-direction: column;
		gap: 0.8rem;
		margin-bottom: 1rem;
		padding: 1.4rem 1.3rem;
		border-radius: var(--radius);
		border: var(--outline);
		box-shadow: var(--shadow);
		background: var(--dots), var(--green);
		color: var(--on-green);

		.eyebrow {
			color: var(--on-green-soft);
		}
	}

	code {
		display: block;
		padding: 0.8rem 1rem;
		border-radius: var(--radius-small);
		background-color: var(--ink);
		color: var(--yellow);
		font-size: 3.4rem;
		font-weight: 800;
		letter-spacing: 0.08em;
		text-align: center;
		user-select: all;
	}

	.key-actions {
		display: flex;
		align-items: center;
		gap: 0.6rem;
	}

	.close {
		padding: 0.6rem 1.2rem;
		border-radius: 999px;
		box-shadow: inset 0 0 0 2px var(--on-green-soft);
		color: inherit;
		font-weight: 800;
	}

	.key-text {
		font-size: 0.9rem;

		b {
			color: var(--yellow);
		}
	}

	.add {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: 0.8rem;
		margin-bottom: 1.4rem;
		padding: 1.2rem 1.3rem;

		label {
			flex: 1 1 14rem;
			display: flex;
			flex-direction: column;
			gap: 0.35rem;
		}
	}

	.error {
		margin-bottom: 1rem;
	}

	h2 {
		margin-bottom: 0.8rem;
	}

	.empty {
		padding: 1.2rem 1.4rem;
	}

	.devices {
		list-style: none;
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: 0.6rem;
	}

	.device {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.6rem 1rem;
		padding: 1rem 1.2rem;
	}

	.who {
		flex: 1 1 14rem;
		display: flex;
		flex-direction: column;

		b {
			font-size: 1.1rem;
			font-weight: 800;
		}

		span {
			font-size: 0.85rem;
		}
	}

	.actions {
		display: flex;
		gap: 0.4rem;
	}

	.hint {
		margin-top: 0.8rem;
		font-size: 0.85rem;
	}
</style>
