import { currentSession } from '@/lib/Session.svelte';

// in development vite proxies /api to the server (see vite.config.ts)
const API_ADDR = '/api/';

export async function request(
	method: string,
	path: string,
	data: object | null = null,
): Promise<any> {
	const body =
		method === 'GET' || method === 'DELETE'
			? undefined
			: JSON.stringify(data);
	const resp = await send(method, path, body, 'application/json');
	return await resp.json();
}

/** sends the request, throws an ApiError when it didn't work */
async function send(
	method: string,
	path: string,
	body: BodyInit | undefined,
	contentType: string,
): Promise<Response> {
	const headers: Record<string, string> = { 'content-type': contentType };

	const token = currentSession()?.token();
	if (token) headers['session-token'] = token;

	let resp: Response;
	try {
		resp = await fetch(API_ADDR + path, { method, headers, body });
	} catch (e: any) {
		throw new ApiError(e.message, { type: 'REQUEST', detail: e.message });
	}

	if (!resp.ok) {
		let err: ApiError;
		try {
			const obj = await resp.json();
			err = new ApiError(obj.message, obj.error);
		} catch (_e) {
			// a proxy's page or a plain text error, statusText is empty on http/2
			err = new ApiError(resp.statusText || `Fehler ${resp.status}`);
		}

		// the session expired or was ended, log in again
		if (err.type === 'INVALID_SESSION_TOKEN' && token) {
			currentSession()?.invalidate();
			window.location.href = '/login';
		}

		throw err;
	}

	return resp;
}

export const get = (path: string) => request('GET', path);
export const post = (path: string, data: object | null = null) =>
	request('POST', path, data);
export const del = (path: string) => request('DELETE', path);

/** a file as the body, e.g. a portrait */
export async function upload(path: string, file: Blob): Promise<any> {
	const resp = await send('POST', path, file, file.type);
	return await resp.json();
}

/** a file from the api, e.g. a portrait, they need the session too */
export async function getBlob(path: string): Promise<Blob> {
	const resp = await send('GET', path, undefined, 'application/json');
	return await resp.blob();
}

export type ErrorType =
	| {
			type:
				| 'LOGIN_INCORRECT'
				| 'TOO_MANY_FAILS'
				| 'TOO_MANY_CODES'
				| 'MISSING_SESSION_TOKEN'
				| 'INVALID_SESSION_TOKEN'
				| 'BUSY'
				| 'FORBIDDEN'
				| 'INVALID_DEVICE_KEY'
				| 'NOT_FOUND';
	  }
	| { type: 'INVALID'; detail: string }
	| { type: 'INTERNAL' | 'REQUEST'; detail: string };

/** what to show of an error caught from a request */
export function message(e: unknown): string {
	return e instanceof Error ? e.message : String(e);
}

export class ApiError extends Error {
	inner: ErrorType;

	constructor(message: string, type: ErrorType | null = null) {
		super(message);

		this.inner = type ?? { type: 'INTERNAL', detail: message };
	}

	get type(): ErrorType['type'] {
		return this.inner.type;
	}
}
