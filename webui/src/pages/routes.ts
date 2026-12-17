import NotFound from './NotFound.svelte';
import Error from './Error.svelte';
import type { Router } from '@/lib';

export { NotFound, Error };

export function register(router: Router) {
	router.register('/', () => import('./Index.svelte'));
	router.register(
		/\/players\/(?<key>[^/]+)/,
		() => import('./Player.svelte'),
	);
	router.register('/matches', () => import('./Matches.svelte'));
	router.register(/\/matches\/(?<id>[^/]+)/, () => import('./Match.svelte'));
	router.register('/profile', () => import('./Profile.svelte'));
	router.register('/admin', () => import('./admin/Users.svelte'));
	router.register('/admin/guests', () => import('./admin/Guests.svelte'));
	router.register('/admin/devices', () => import('./admin/Devices.svelte'));
	router.register('/login', () => import('./Login.svelte'));
}
