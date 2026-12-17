import type { Hits } from '@/api/players';

/** the segments clockwise from the top */
export const ORDER = [
	20, 1, 18, 4, 13, 6, 10, 15, 2, 17, 3, 19, 7, 16, 8, 11, 14, 9, 12, 5,
];

/** the radii of a real board in mm */
export const R = {
	bullseye: 6.35,
	bull: 15.9,
	tripleIn: 99,
	tripleOut: 107,
	doubleIn: 162,
	doubleOut: 170,
};

export type Area = {
	/** like T20, D16, 20, 25, Bull */
	label: string;
	/** the svg path */
	d: string;
	hits: number;
};

function point(r: number, deg: number): string {
	const a = (deg * Math.PI) / 180;
	return `${(r * Math.sin(a)).toFixed(2)},${(-r * Math.cos(a)).toFixed(2)}`;
}

/** a piece of a ring, the angles clockwise from the top */
function sector(r1: number, r2: number, a1: number, a2: number): string {
	return (
		`M${point(r1, a1)}L${point(r2, a1)}` +
		`A${r2},${r2} 0 0 1 ${point(r2, a2)}` +
		`L${point(r1, a2)}A${r1},${r1} 0 0 0 ${point(r1, a1)}Z`
	);
}

function circle(r: number): string {
	return `M0,${-r}A${r},${r} 0 1 1 0,${r}A${r},${r} 0 1 1 0,${-r}Z`;
}

/** every area of the board with how often it was hit */
export function areas(hits: Hits[]): Area[] {
	const h = (i: number, m: number) => hits[i]?.[m] ?? 0;
	const list: Area[] = [];
	ORDER.forEach((s, k) => {
		const a1 = k * 18 - 9;
		const a2 = k * 18 + 9;
		list.push(
			{
				label: `D${s}`,
				d: sector(R.doubleIn, R.doubleOut, a1, a2),
				hits: h(s, 1),
			},
			{
				label: `${s}`,
				d: sector(R.tripleOut, R.doubleIn, a1, a2),
				hits: h(s, 0),
			},
			{
				label: `T${s}`,
				d: sector(R.tripleIn, R.tripleOut, a1, a2),
				hits: h(s, 2),
			},
			{
				label: `${s}`,
				d: sector(R.bull, R.tripleIn, a1, a2),
				hits: h(s, 0),
			},
		);
	});
	// the ring of the bull, with the bullseye cut out
	list.push(
		{
			label: '25',
			d: circle(R.bull) + circle(R.bullseye),
			hits: h(21, 0),
		},
		{ label: 'Bull', d: circle(R.bullseye), hits: h(21, 1) },
	);
	return list;
}

/** where the number of a segment is written */
export function numberAt(k: number, r: number): { x: number; y: number } {
	const a = (k * 18 * Math.PI) / 180;
	return { x: r * Math.sin(a), y: -r * Math.cos(a) };
}

/** the colours of a comic burst: light yellow to red, hotter is more */
const STOPS: [number, [number, number, number]][] = [
	[0, [255, 243, 196]],
	[0.4, [255, 208, 42]],
	[0.75, [247, 148, 29]],
	[1, [232, 67, 43]],
];

/** the colour of t between 0 and 1 */
export function heat(t: number): string {
	t = Math.max(0, Math.min(1, t));
	for (let i = 1; i < STOPS.length; i++) {
		const [t1, c1] = STOPS[i];
		const [t0, c0] = STOPS[i - 1];
		if (t <= t1) {
			const f = (t - t0) / (t1 - t0);
			const c = c0.map((v, j) => Math.round(v + (c1[j] - v) * f));
			return `rgb(${c.join(',')})`;
		}
	}
	return 'rgb(232,67,43)';
}

/** the legend as a css gradient */
export const HEAT_GRADIENT = `linear-gradient(90deg, ${STOPS.map(
	([t, c]) => `rgb(${c.join(',')}) ${t * 100}%`,
).join(', ')})`;

export type Favourite = {
	/** 1-20 or 25 */
	segment: number;
	total: number;
	single: number;
	double: number;
	triple: number;
};

/** the segments hit most, misses not included */
export function favourites(hits: Hits[], n = 5): Favourite[] {
	const list: Favourite[] = [];
	for (let i = 1; i < hits.length; i++) {
		const [single, double, triple] = hits[i];
		const total = single + double + triple;
		if (total > 0)
			list.push({
				segment: i === 21 ? 25 : i,
				total,
				single,
				double,
				triple,
			});
	}
	list.sort((a, b) => b.total - a.total);
	return list.slice(0, n);
}
