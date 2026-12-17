import NotFound from './NotFound.svelte';
import Error from './Error.svelte';
import type { Router } from '@/lib';

export { NotFound, Error };

export function register(router: Router) {
	router.register('/', () => import('./Index.svelte'));
	router.register(
		/\/spieler\/(?<key>[^/]+)/,
		() => import('./Player.svelte'),
	);
	router.register('/spiele', () => import('./Matches.svelte'));
	router.register(/\/spiel\/(?<id>[^/]+)/, () => import('./Match.svelte'));
	router.register('/profil', () => import('./Profile.svelte'));
	router.register('/admin', () => import('./admin/Users.svelte'));
	router.register('/admin/gaeste', () => import('./admin/Guests.svelte'));
	router.register('/admin/geraete', () => import('./admin/Devices.svelte'));
	router.register('/login', () => import('./Login.svelte'));
}
