import type { User } from './auth';
import { del, get, post, upload } from './lib';

export type Device = {
	id: number;
	name: string;
	/** seconds */
	createdAt: number;
	/** seconds, null if it never connected */
	lastSeen: number | null;
	/** seconds, when the open setup code ends, null without one */
	codeExpires: number | null;
};

/** a setup code the device types, only returned when it is made */
export type SetupCode = {
	device: Device;
	/** 6 digits */
	code: string;
	/** seconds */
	expiresAt: number;
};

export async function users(): Promise<User[]> {
	return await get('admin/users');
}

export type NewUser = {
	username: string;
	name: string;
	password: string;
	isAdmin: boolean;
};

export const emptyUser = (): NewUser => ({
	username: '',
	name: '',
	password: '',
	isAdmin: false,
});

export async function createUser(user: NewUser): Promise<User> {
	return await post('admin/users', user);
}

/** only what is set changes, a new password ends the sessions */
export async function updateUser(
	id: number,
	change: { name?: string; password?: string; isAdmin?: boolean },
): Promise<User> {
	return await post(`admin/users/${id}`, change);
}

/** only users without matches, not oneself and not the last admin */
export async function removeUser(id: number): Promise<void> {
	await del(`admin/users/${id}`);
}

export async function uploadUserAvatar(id: number, image: Blob): Promise<User> {
	return await upload(`admin/users/${id}/avatar`, image);
}

export async function devices(): Promise<Device[]> {
	return await get('admin/devices');
}

/** the setup code is only returned this once */
export async function createDevice(name: string): Promise<SetupCode> {
	return await post('admin/devices', { name });
}

/** a new setup code, the device's old key and code stop working */
export async function newDeviceCode(id: number): Promise<SetupCode> {
	return await post(`admin/devices/${id}/code`);
}

export async function removeDevice(id: number): Promise<void> {
	await del(`admin/devices/${id}`);
}

/** what a token reads: only the winner of the week, or what a logged in
 * user reads */
export type TokenKind = 'week' | 'stats';

export const TOKEN_KINDS: { value: TokenKind; label: string }[] = [
	{ value: 'week', label: 'Winner of the week' },
	{ value: 'stats', label: 'All stats' },
];

/** a token another program reads Pfilomat with (the office display) */
export type ApiToken = {
	id: number;
	name: string;
	kind: TokenKind;
	/** off: the token reads nothing */
	active: boolean;
	/** seconds, when the token was made */
	createdAt: number;
	/** seconds, null if it was never used */
	lastSeen: number | null;
};

/** the token itself is only returned when it is made */
export type MadeToken = {
	apiToken: ApiToken;
	token: string;
};

export async function apiTokens(): Promise<ApiToken[]> {
	return await get('admin/tokens');
}

export async function createApiToken(
	name: string,
	kind: TokenKind,
): Promise<MadeToken> {
	return await post('admin/tokens', { name, kind });
}

/** the kind and the switch, the server logs what changed */
export async function changeApiToken(
	id: number,
	kind: TokenKind,
	active: boolean,
): Promise<ApiToken> {
	return await post(`admin/tokens/${id}`, { kind, active });
}

export async function removeApiToken(id: number): Promise<void> {
	await del(`admin/tokens/${id}`);
}

/** left out of the stats and lists, or taken back */
export async function archiveMatch(
	id: string,
	archived: boolean,
): Promise<void> {
	await post(`admin/matches/${encodeURIComponent(id)}/archive`, {
		archived,
	});
}

export type Guest = {
	id: string;
	name: string;
	/** seconds */
	createdAt: number;
	/** how many matches they played */
	matches: number;
};

export async function guests(): Promise<Guest[]> {
	return await get('admin/guests');
}

/** the guest becomes a new user, their matches move to them */
export async function guestToUser(
	id: string,
	user: NewUser,
): Promise<{ user: User; matches: number }> {
	return await post(`admin/guests/${encodeURIComponent(id)}/user`, user);
}

/** gives the guest's matches to an existing user, the guest is gone then */
export async function mergeGuest(
	id: string,
	userId: number,
): Promise<{ matches: number }> {
	return await post(`admin/guests/${encodeURIComponent(id)}/merge`, {
		userId,
	});
}
