import type { Request } from 'chuchi';
import { getContext } from 'svelte';
import * as routes from './pages/routes';
import type LoadProps from './lib/LoadProps';
import type { Component, ComponentModule, Route, Router } from './lib';

export function getRouter(): Router {
	return getContext('router');
}

export type RoutePage = {
	component: Component;
	props: Record<string, any>;
};

export type RouteResponse = {
	page?: RoutePage;
	redirect?: string;
};

export async function handleRoute(
	req: Request,
	route: Route | null,
	loadProps: LoadProps,
): Promise<RouteResponse> {
	if (!route) {
		return { page: { component: routes.NotFound, props: {} } };
	}

	let comp: ComponentModule;
	let pageProps: Record<string, any>;
	try {
		comp = await route.load(req);

		pageProps = route.toProps(req);

		if (typeof comp.loadProps === 'function') {
			const nProps = await comp.loadProps(pageProps, loadProps);
			if (nProps) pageProps = { ...pageProps, ...nProps };
		}

		if (loadProps.redirect) return { redirect: loadProps.redirect };
	} catch (e) {
		console.log('error', e);
		return {
			page: { component: routes.Error, props: { error: e } },
		};
	}

	return { page: { component: comp.default, props: pageProps } };
}
