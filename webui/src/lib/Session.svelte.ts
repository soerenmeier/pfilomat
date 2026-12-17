import { getContext } from 'svelte';
import { login, logout, session, type User } from '@/api/auth';
import { ApiError } from '@/api/lib';

const STORAGE_KEY = 'SESSION_TOKEN';

/**
 * The logged in user, like in webtoolbelt the token is in localStorage and
 * every request sends it as the `session-token` header
 */
export default class Session {
	user = $state<User | null>(null);
	private _token: string | null = null;

	/** will not throw */
	static async init(): Promise<Session> {
		const me = new Session();
		/* @ts-ignore */
		globalThis.SESSION = me;

		const token = localStorage.getItem(STORAGE_KEY);
		if (!token) return me;

		me._token = token;
		try {
			// the session might get renewed
			const auth = await session();
			me.user = auth.user;
		} catch (e) {
			console.error('session invalid', e);
			// offline or a server error doesn't end the session
			if (
				e instanceof ApiError &&
				['INVALID_SESSION_TOKEN', 'MISSING_SESSION_TOKEN'].includes(
					e.type,
				)
			) {
				me.invalidate();
			}
		}

		return me;
	}

	token(): string | null {
		return this._token;
	}

	async login(username: string, password: string) {
		const auth = await login(username, password);
		this._token = auth.session.token;
		localStorage.setItem(STORAGE_KEY, auth.session.token);
		this.user = auth.user;
	}

	async logout() {
		try {
			await logout();
		} finally {
			this.invalidate();
		}
	}

	invalidate() {
		this._token = null;
		localStorage.removeItem(STORAGE_KEY);
		this.user = null;
	}
}

export function getSession(): Session {
	return getContext('session');
}

/** the session outside of components, e.g. in the api */
export function currentSession(): Session | undefined {
	/* @ts-ignore */
	return globalThis.SESSION;
}
