import { getBlob } from '@/api/lib';

/**
 * The portraits as data urls. They need the session header, so an img
 * can't load them itself, and the content security policy of the server
 * only allows data: urls besides its own (no blob:). The change time is
 * part of the key, a new portrait is loaded again.
 */
const cache = new Map<string, Promise<string>>();

export function avatarUrl(userId: number, changed: number): Promise<string> {
	const key = `${userId}:${changed}`;
	let url = cache.get(key);
	if (!url) {
		// the time in the url lets the browser keep it
		url = getBlob(`avatars/${userId}?v=${changed}`).then(toDataUrl);
		// a failed one is tried again next time
		url.catch(() => cache.delete(key));
		cache.set(key, url);
	}
	return url;
}

export function toDataUrl(blob: Blob): Promise<string> {
	return new Promise((resolve, reject) => {
		const reader = new FileReader();
		reader.onload = () => resolve(reader.result as string);
		reader.onerror = () => reject(reader.error);
		reader.readAsDataURL(blob);
	});
}
