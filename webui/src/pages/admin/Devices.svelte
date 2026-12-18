<script module lang="ts">
	import { apiTokens, devices } from '@/api/admin';

	export async function loadProps() {
		const [list, tokens] = await Promise.all([devices(), apiTokens()]);
		return { list, tokens };
	}
</script>

<script lang="ts">
	import {
		createDevice,
		newDeviceCode,
		removeDevice,
		type ApiToken,
		type Device,
		type SetupCode,
	} from '@/api/admin';
	import { message } from '@/api/lib';
	import AdminTabs from '@/components/AdminTabs.svelte';
	import Button from '@/components/Button.svelte';
	import ApiTokens from '@/components/ApiTokens.svelte';
	import { ago, formatDate, formatPlainDate, formatTime } from '@/lib/format';

	const { list, tokens }: { list: Device[]; tokens: ApiToken[] } = $props();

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
	<section class="once" aria-live="polite">
		<p class="eyebrow">Code for “{created.device.name}”</p>
		<code class="n code">{spaced(created.code)}</code>
		<p>
			Type these 6 digits into the Pfilomat app on the device. The code
			works <b>once</b>
			and until {until(created.expiresAt)}; it is only shown now. If it is
			lost, choose “New code” at the device.
		</p>
		<button type="button" onclick={() => (created = null)}>Done</button>
	</section>
{/if}

<form class="card add-form" onsubmit={create}>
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
	<ul class="rows">
		{#each all as d (d.id)}
			<li class="card">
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

<ApiTokens list={tokens} />

<style lang="scss">
	/* the setup code big, to read out */
	.code {
		font-size: 3.4rem;
		letter-spacing: 0.08em;
		text-align: center;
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

	.actions {
		display: flex;
		gap: 0.4rem;
	}

	.hint {
		margin-top: 0.8rem;
		font-size: 0.85rem;
	}
</style>
