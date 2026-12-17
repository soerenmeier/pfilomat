// Fills a development server with random but valid matches, for trying the
// webui. Plays like humans of different skill: aims at T20, sets up and
// throws at doubles, busts, mistypes and undoes.
//
//   node scripts/seed.mjs [server] [username] [password] [matches]
//   node scripts/seed.mjs http://127.0.0.1:8080 admin testtest1 40
//
// Adds a device "Seed", pairs it with its setup code and plays the users of
// the server plus two guests. The matches are spread over the last weeks by
// their startedAt, but the webui shows the server's receive time: there
// they all are from now.

const [
	server = 'http://127.0.0.1:8080',
	username = 'admin',
	password = 'testtest1',
	count = '40',
] = process.argv.slice(2);

async function api(method, path, body, headers = {}) {
	const resp = await fetch(`${server}/api/${path}`, {
		method,
		headers: { 'content-type': 'application/json', ...headers },
		body: body === undefined ? undefined : JSON.stringify(body),
	});
	const json = await resp.json();
	if (!resp.ok) throw new Error(`${method} ${path}: ${json.message}`);
	return json;
}

const rand = n => Math.floor(Math.random() * n);
const chance = p => Math.random() < p;

// clockwise from the top, for darts that land next to the target
const ORDER = [
	20, 1, 18, 4, 13, 6, 10, 15, 2, 17, 3, 19, 7, 16, 8, 11, 14, 9, 12, 5,
];

function neighbour(segment) {
	const i = ORDER.indexOf(segment);
	return ORDER[(i + (chance(0.5) ? 1 : 19)) % 20];
}

/** where a dart aimed at segment/mult lands, skill 0..1 */
function throwAt(segment, mult, skill) {
	if (segment === 25) {
		const r = Math.random();
		if (r < 0.12 + skill * 0.2) return { segment: 25, mult: mult };
		if (r < 0.35 + skill * 0.3) return { segment: 25, mult: 1 };
		return { segment: 1 + rand(20), mult: 1 };
	}
	if (!chance(0.55 + skill * 0.35)) segment = neighbour(segment);
	if (mult === 3) {
		if (chance(0.06 + skill * 0.3)) return { segment, mult: 3 };
		return { segment, mult: 1 };
	}
	if (mult === 2) {
		const r = Math.random();
		if (r < 0.12 + skill * 0.3) return { segment, mult: 2 };
		if (r < 0.6) return { segment, mult: 1 };
		return { segment: 0, mult: 1 };
	}
	if (chance(0.03)) return { segment: 0, mult: 1 };
	if (chance(0.04 + skill * 0.04)) return { segment, mult: 3 };
	return { segment, mult: 1 };
}

/** what to aim at with this rest */
function aim(rest, doubleOut) {
	if (!doubleOut) {
		if (rest <= 20) return [rest, 1];
		if (rest <= 60 && rest % 3 === 0) return [rest / 3, 3];
		if (rest <= 40 && rest % 2 === 0) return [rest / 2, 2];
		if (rest === 50 || rest === 25) return [25, rest / 25];
		return rest > 80 ? [20, 3] : [Math.min(20, rest - 20), 1];
	}
	if (rest === 50) return [25, 2];
	if (rest <= 40 && rest % 2 === 0) return [rest / 2, 2];
	if (rest <= 60) {
		// leave a double, best 32 or 40
		for (const leave of [40, 32, 16, 8, 20, 24, 36, 4, 2]) {
			const s = rest - leave;
			if (s >= 1 && s <= 20) return [s, 1];
		}
		return [rest % 2 ? 1 : 2, 1];
	}
	if (rest <= 100) {
		for (let s = 20; s >= 10; s--) {
			const leave = rest - 3 * s;
			if (leave > 1 && leave <= 40 && leave % 2 === 0) return [s, 3];
		}
	}
	return chance(0.85) ? [20, 3] : [19, 3];
}

/** one match, the inputs as the device would type them */
function play(start, doubleOut, skills, legsToWin, endEarly) {
	const inputs = [];
	let at = Date.now();
	const t = gap => (at += gap);
	const won = skills.map(() => 0);
	let leg = 0;

	for (;;) {
		const rests = skills.map(() => start);
		let player = leg % skills.length;
		let winner = null;
		while (winner === null) {
			const before = rests[player];
			let rest = before;
			for (let d = 0; d < 3; d++) {
				// a typo, taken back right away
				if (chance(0.02)) {
					inputs.push({
						kind: 'dart',
						segment: 1 + rand(20),
						mult: 1,
						at: t(2500),
					});
					inputs.push({ kind: 'undo', at: t(1500) });
				}
				const [s, m] = aim(rest, doubleOut);
				const dart = throwAt(s, m, skills[player]);
				inputs.push({ kind: 'dart', ...dart, at: t(d ? 2500 : 9000) });
				const left = rest - dart.segment * dart.mult;
				const bust =
					left < 0 ||
					(doubleOut && left === 1) ||
					(left === 0 && doubleOut && dart.mult !== 2);
				if (bust) {
					rest = before;
					break;
				}
				rest = left;
				if (rest === 0) {
					winner = player;
					break;
				}
			}
			rests[player] = rest;
			player = (player + 1) % skills.length;
			// a match that is still going
			if (endEarly && inputs.length > endEarly) return inputs;
		}
		won[winner]++;
		leg++;
		if (won[winner] >= legsToWin) {
			inputs.push({ kind: 'end', at: t(20000) });
			return inputs;
		}
		inputs.push({ kind: 'nextLeg', at: t(30000) });
	}
}

const auth = await api('POST', 'auth/login', { username, password });
const session = { 'session-token': auth.session.token };
const users = await api('GET', 'admin/users', undefined, session);
// like the app at the board: the setup code for the key
const { code } = await api('POST', 'admin/devices', { name: 'Seed' }, session);
const { key } = await api('POST', 'device/pair', { code });
const device = { 'device-key': key };

const players = [
	...users.map(u => ({
		ref: { user: u.id },
		skill: 0.2 + Math.random() * 0.7,
	})),
	{ ref: { guest: { id: 'g-mia', name: 'Mia' } }, skill: 0.5 },
	{ ref: { guest: { id: 'g-gast-1', name: 'Gast 1' } }, skill: 0.15 },
];

const n = Number(count);
const day = 24 * 3600 * 1000;
for (let i = 0; i < n; i++) {
	const start = chance(0.7) ? 501 : 301;
	const doubleOut = start === 501;
	const many = chance(0.25) ? 3 : 2;
	const pick = [...players].sort(() => Math.random() - 0.5).slice(0, many);
	const last = i === n - 1;
	// oldest first, a few per evening
	const startedAt = last
		? Date.now() - 600000
		: Date.now() - (n - i) * 1.5 * day + rand(4) * 3600 * 1000;
	const inputs = play(
		start,
		doubleOut,
		pick.map(p => p.skill),
		chance(0.5) ? 2 : 3,
		last ? 60 : 0,
	);
	// the times of the inputs from the start of the match
	const offset = startedAt - inputs[0].at + 5000;
	for (const input of inputs) input.at += offset;
	const id = `seed-${startedAt}-${rand(1e6)}`;
	await api(
		'PUT',
		`device/matches/${id}`,
		{
			settings: { game: 'x01', start, doubleOut },
			startedAt,
			players: pick.map(p => p.ref),
			inputs,
		},
		device,
	);
}
console.log(`${n} matches added`);
