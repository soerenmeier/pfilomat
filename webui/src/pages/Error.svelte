<script lang="ts">
	const { error }: { error: any } = $props();
</script>

<div class="card msg">
	<p class="eyebrow">Bust</p>
	<h1>{error?.message ?? error}</h1>
	<a href="/">Back to the overview</a>
</div>

<style lang="scss">
	.msg {
		max-width: 30rem;
		margin: 1rem auto 0;
		padding: 1.8rem 1.5rem;
		text-align: center;

		h1 {
			margin: 0.3rem 0 1rem;
			font-size: 1.6rem;
		}
	}
</style>
