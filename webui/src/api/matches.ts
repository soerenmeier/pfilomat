import { get } from './lib';
import type { Player, Stats } from './players';

/** what is played, Cricket comes later */
export type GameKind = 'x01';

export type Settings = {
	game: GameKind;
	/** x01: 501 or 301 */
	start: number;
	doubleOut: boolean;
};

export type MatchPlayer = Player & {
	legsWon: number;
	average: number;
};

export type Summary = {
	id: string;
	settings: Settings;
	/** milliseconds, the clock of the device */
	startedAt: number;
	/** seconds, when the server first got it: the time to show */
	receivedAt: number;
	ended: boolean;
	/** left out of the stats, only admins see it */
	archived: boolean;
	/** how many legs were finished */
	legsPlayed: number;
	players: MatchPlayer[];
};

export type Visit = {
	/** the position in the throwing order */
	player: number;
	/** what was needed before the visit */
	rest: number;
	/** like T20, D16, Bull, 25, 0 */
	darts: string[];
	points: number;
	bust: boolean;
	checkout: boolean;
};

export type Leg = {
	starter: number;
	winner: number | null;
	visits: Visit[];
};

export type MatchDetail = Summary & {
	/** per player, in the throwing order */
	stats: Stats[];
	legs: Leg[];
	/** how many inputs were typed, undos included */
	inputs: number;
	undos: number;
};

export const PAGE = 30;

/** newest first, 30 at a time, `after` the last match of the page before;
 * `archived` adds the archived ones, for admins */
export async function matches(
	after?: string,
	archived = false,
): Promise<Summary[]> {
	const q = new URLSearchParams();
	if (after) q.set('after', after);
	if (archived) q.set('archived', 'true');
	const query = q.toString();
	return await get('matches' + (query ? `?${query}` : ''));
}

/** when the server got the match, in milliseconds */
export const shownAt = (m: Summary) => m.receivedAt * 1000;

export async function match(id: string): Promise<MatchDetail> {
	return await get(`matches/${encodeURIComponent(id)}`);
}

/** the one who won the most legs of an ended match, null for a tie */
export function winner(m: Summary): number | null {
	if (!m.ended) return null;
	const most = Math.max(...m.players.map(p => p.legsWon));
	const lead = m.players.flatMap((p, i) => (p.legsWon === most ? [i] : []));
	return most > 0 && lead.length === 1 ? lead[0] : null;
}

/** the visits of a leg as rounds: the k-th visit of each player is round
 * k, null where a player didn't throw (yet) */
export function rounds(leg: Leg, players: number): (Visit | null)[][] {
	const rows: (Visit | null)[][] = [];
	const count = Array<number>(players).fill(0);
	for (const v of leg.visits) {
		const k = count[v.player]++;
		if (!rows[k]) rows[k] = Array<Visit | null>(players).fill(null);
		rows[k][v.player] = v;
	}
	return rows;
}

/** what is left after the visit, a bust leaves it as it was */
export const after = (v: Visit) => (v.bust ? v.rest : v.rest - v.points);
