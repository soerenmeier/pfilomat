import { post, upload } from './lib';

export type User = {
	id: number;
	username: string;
	name: string;
	isAdmin: boolean;
	/** seconds of the last change of the portrait, null without one */
	avatar: number | null;
};

export type Authenticated = {
	user: User;
	session: {
		token: string;
		/** in seconds */
		expiresAt: number;
	};
};

export async function login(
	username: string,
	password: string,
): Promise<Authenticated> {
	return await post('auth/login', { username, password });
}

/** the user of the session token, renews the session */
export async function session(): Promise<Authenticated> {
	return await post('auth/session');
}

export async function logout(): Promise<void> {
	await post('auth/logout');
}

/** ends the other sessions, this one stays */
export async function changePassword(old: string, nw: string): Promise<void> {
	await post('auth/password', { old, new: nw });
}

/** the own portrait, a jpeg, png or webp up to 2 MB */
export async function uploadAvatar(image: Blob): Promise<User> {
	return await upload('auth/avatar', image);
}
