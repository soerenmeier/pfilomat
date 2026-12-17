import App from './App.svelte';
import * as routes from './pages/routes';
import { handleRoute } from './main';
import { Router as ChuchiRouter } from 'chuchi';
import { mount, tick } from 'svelte';
import { Writable } from 'chuchi/stores';
import LoadProps from './lib/LoadProps';
import Session from './lib/Session.svelte';
import type { Router } from './lib';

async function main() {
	const router: Router = new ChuchiRouter();

	const context = new Map();
	context.set('router', router);

	routes.register(router);

	const session = await Session.init();
	context.set('session', session);

	let mounted = false;
	const pageStore = new Writable<any>(null);

	router.onRoute(async (req, route, routing) => {
		// everything but the login is only for logged in users
		if (!session.user && req.url.pathname !== '/login') {
			router.open('/login');
			return;
		}
		if (session.user && req.url.pathname === '/login') {
			router.open('/');
			return;
		}

		const loadProps = new LoadProps({ router, route, req });
		const { page, redirect } = await handleRoute(req, route, loadProps);

		if (redirect) {
			router.open(redirect);
			return;
		}

		if (await routing.dataReady()) return;

		pageStore.set(page);

		if (!mounted) {
			mounted = true;
			mount(App, {
				target: document.body,
				props: { page: pageStore },
				context,
			});
		}

		await tick();

		routing.domReady();
	});

	router.initClient();
}
main();
