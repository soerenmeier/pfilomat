import { get } from './lib';
import type { Summary } from './matches';

/** [single, double, triple] */
export type Hits = [number, number, number];

export type Stats = {
	matches: number;
	legs: number;
	legsWon: number;
	darts: number;
	/** what counted, busts don't */
	points: number;
	first9Darts: number;
	first9Points: number;
	visits: number;
	busts: number;
	/** visits of 100+ */
	tons: number;
	/** visits of 140+ */
	tonForties: number;
	/** 180s */
	max: number;
	highVisit: number;
	bestFinish: number;
	/** the fewest darts of a won leg */
	bestLeg: number | null;
	doubleTries: number;
	checkouts: number;
	/** 22 entries: 0 the misses, 1-20 the segments, 21 the bull (single
	 * is 25, double the bullseye) */
	hits: Hits[];
	average: number;
	first9Average: number;
	/** in percent */
	checkoutRate: number;
};

export type Player = {
	/** `u1` or `g<id>` */
	key: string;
	name: string;
	guest: boolean;
	userId: number | null;
	/** seconds of the last change of the portrait */
	avatar: number | null;
};

export type PlayerSummary = Player & {
	stats: Stats;
	/** milliseconds, the clock of the server, 0 if never */
	lastPlayed: number;
};

export type PlayerDetail = Player & {
	stats: Stats;
	/** [start, stats], 501 first */
	byStart: [number, Stats][];
	/** [when the server got it in ms, average, start] of each match,
	 * oldest first */
	averages: [number, number, number][];
	/** newest first */
	matches: Summary[];
};

/** everyone who played, users first */
export async function players(): Promise<PlayerSummary[]> {
	return await get('players');
}

export async function player(key: string): Promise<PlayerDetail> {
	return await get(`players/${encodeURIComponent(key)}`);
}
