'use strict';

// The app at the board. It works offline: the players are cached, every
// input of a match is logged with its time and sent to the server when it
// can be reached (see "sync"). The server replays the log for the stats.

const MAX = 8;
// the pause after a visit before the next player, like the bar in style.css
const SWITCH_MS = 500;
const KEY = 'pfilomat-device-key';
const CURRENT = 'pfilomat-current';
const PLAYERS = 'pfilomat-players';
const OUTBOX = 'pfilomat-outbox';

const $ = sel => document.querySelector(sel);
const el = (tag, cls, html) => {
	const e = document.createElement(tag);
	if (cls) e.className = cls;
	if (html !== undefined) e.innerHTML = html;
	return e;
};
const esc = s => String(s).replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const uuid = () => crypto.randomUUID();
const loadJson = (k, def) => {
	try { return JSON.parse(localStorage.getItem(k)) ?? def; } catch { return def; }
};
const saveJson = (k, v) => localStorage.setItem(k, JSON.stringify(v));

const UNDO = '<svg viewBox="0 0 24 24"><path d="M12.5 8c-2.6 0-5 1-6.9 2.6L2 7v9h9l-3.6-3.6A8 8 0 0 1 20.1 16l2.4-.8A10.5 10.5 0 0 0 12.5 8z"/></svg>';

// ---------- server ----------

class ApiError extends Error {
	constructor(status, message, key) {
		super(message);
		// the device key that was sent
		this.key = key;
		this.status = status;
	}
}

async function api(method, path, body) {
	const key = localStorage.getItem(KEY) || '';
	const resp = await fetch('/api' + path, {
		method,
		headers: {
			'device-key': key,
			...(body ? { 'content-type': 'application/json' } : {}),
		},
		body: body ? JSON.stringify(body) : undefined,
		// a connection that hangs after a wifi drop would stop the syncing
		signal: AbortSignal.timeout(15_000),
	});
	if (!resp.ok) {
		let msg = resp.statusText;
		try { msg = (await resp.json()).message; } catch { /* not json */ }
		throw new ApiError(resp.status, msg, key);
	}
	return resp;
}

// ---------- players ----------

// u<id> for users, g<uuid> for guests, like the keys of the server
let people = [];

function setPeople(data) {
	people = [
		...data.users.map(u => ({ id: 'u' + u.id, name: u.name, img: u.img || null })),
		...data.guests.map(g => ({ id: 'g' + g.id, name: g.name, guest: true })),
	];
}

const person = id => people.find(p => p.id === id) || { id, name: '?', guest: true };
const initials = name => name.split(/\s+/).map(w => w[0] || '').join('').slice(0, 2).toUpperCase();
const face = id => {
	const p = person(id);
	return p.img ? `<img src="${p.img}" alt="">` : `<span class="gface">${esc(initials(p.name))}</span>`;
};

// the portraits as data urls, so they work offline too
async function avatarUrl(user) {
	const cached = loadJson(PLAYERS, null)?.users?.find(u => u.id === user.id);
	if (cached?.avatar === user.avatar && cached.img) return cached.img;
	const blob = await (await api('GET', `/avatars/${user.id}?v=${user.avatar}`)).blob();
	return await new Promise(res => {
		const r = new FileReader();
		r.onload = () => res(r.result);
		r.readAsDataURL(blob);
	});
}

// guests made in this run, kept until the server lists them (like the
// native app): sync() may send one while the players load, then it is
// neither in the outbox nor in the answer, and a match would send it as "?"
const localGuests = new Map();

async function refreshPlayers() {
	const unsent = loadJson(OUTBOX, emptyOutbox()).guests;
	const data = await (await api('GET', '/device/players')).json();
	for (const u of data.users) {
		u.img = u.avatar ? await avatarUrl(u).catch(() => null) : null;
	}
	// guests made here that the server doesn't know yet
	const local = [...unsent, ...loadJson(OUTBOX, emptyOutbox()).guests, ...localGuests.values()];
	for (const g of local) {
		if (!data.guests.some(x => x.id === g.id)) data.guests.push(g);
		else localGuests.delete(g.id);
	}
	saveJson(PLAYERS, data);
	setPeople(data);
}

// ---------- sync ----------
//
// The outbox keeps what the server doesn't have yet: new guests, matches
// that changed (the whole match is sent again) and deleted matches. It is
// sent right after a change and again every few seconds while it fails.
// What the server refuses is set aside, so it doesn't block the rest, and
// the screen says "Nicht gespeichert" (like the native app).

const emptyOutbox = () => ({ guests: [], matches: {}, deletes: [] });
let syncing = false;
let syncState = 'ok'; // ok | pending | offline
let retry;
// matches the server refused in this run, tried again when they change;
// a copy stays under pfilomat-rejected-<id>
const refused = new Set();
// the server won't take it as it is; a timeout or too many come again
const isRefused = e =>
	e.status >= 400 && e.status < 500 && ![401, 408, 429].includes(e.status);

function queue(fn) {
	const box = loadJson(OUTBOX, emptyOutbox());
	fn(box);
	saveJson(OUTBOX, box);
	sync();
}

function queueMatch(r) {
	refused.delete(r.id);
	queue(box => {
		// a copy from before a reload may be newer: rev only goes up, else
		// sync() could drop this change as already sent
		const old = box.matches[r.id];
		if (old && old.rev >= r.rev) r.rev = old.rev + 1;
		box.matches[r.id] = r;
	});
}

function queueDelete(id) {
	refused.delete(id);
	queue(box => {
		delete box.matches[id];
		box.deletes.push(id);
	});
}

function matchBody(rec) {
	return {
		// matches from before the kind are x01 too
		settings: { game: 'x01', ...rec.settings },
		startedAt: rec.startedAt,
		players: rec.players.map(id => id.startsWith('u')
			? { user: +id.slice(1) }
			: { guest: { id: id.slice(1), name: person(id).name } }),
		inputs: rec.inputs,
	};
}

async function sync() {
	if (syncing) return;
	syncing = true;
	clearTimeout(retry);
	try {
		let box = loadJson(OUTBOX, emptyOutbox());
		for (const g of box.guests) {
			try {
				await api('POST', '/device/guests', g);
			} catch (e) {
				if (!isRefused(e)) throw e;
				// only logged like the native app: nothing changes it later,
				// it would say "Nicht gespeichert" until a reload
				console.error('guest not saved', g.id, e.status, e.message);
			}
			queue0(b => { b.guests = b.guests.filter(x => x.id !== g.id); });
		}
		for (const r of Object.values(box.matches)) {
			let no = false;
			try {
				await api('PUT', `/device/matches/${r.id}`, matchBody(r));
			} catch (e) {
				// keep it out of the way, it is still on this device
				if (!isRefused(e)) throw e;
				console.error('match not saved', r.id, e.status, e.message);
				saveJson('pfilomat-rejected-' + r.id, r);
				no = true;
			}
			// only done when it didn't change meanwhile
			queue0(b => {
				if (b.matches[r.id]?.rev !== r.rev) return;
				delete b.matches[r.id];
				if (no) refused.add(r.id);
			});
		}
		box = loadJson(OUTBOX, emptyOutbox());
		for (const id of box.deletes) {
			try {
				await api('DELETE', `/device/matches/${id}`);
			} catch (e) {
				// gone already, or a leg was won: the server keeps it
				if (![400, 404, 409].includes(e.status)) throw e;
				if (e.status !== 404) console.error('delete not taken', id, e.message);
			}
			queue0(b => { b.deletes = b.deletes.filter(x => x !== id); });
		}
		box = loadJson(OUTBOX, emptyOutbox());
		const left = box.guests.length + Object.keys(box.matches).length + box.deletes.length;
		syncState = left ? 'pending' : 'ok';
		if (left) retry = setTimeout(sync, 300);
	} catch (e) {
		// not when it was paired anew while the old key was sent
		if (e.status === 401 && e.key === (localStorage.getItem(KEY) || '')) {
			localStorage.removeItem(KEY);
			show('connect');
		}
		syncState = 'offline';
		retry = setTimeout(sync, 10_000);
	} finally {
		syncing = false;
		renderSync();
	}
}

// changes the outbox without sending
function queue0(fn) {
	const box = loadJson(OUTBOX, emptyOutbox());
	fn(box);
	saveJson(OUTBOX, box);
}

function renderSync() {
	const box = loadJson(OUTBOX, emptyOutbox());
	const open = Object.keys(box.matches).length + box.deletes.length;
	const state = refused.size ? 'refused'
		: syncState === 'offline' ? 'offline'
			: open ? 'pending' : 'ok';
	const text = {
		refused: 'Not saved',
		offline: 'Offline',
		pending: 'Saving…',
		ok: 'Saved',
	}[state];
	document.querySelectorAll('[data-sync]').forEach(s => {
		s.className = s.className.replace(/ ?(pending|offline|refused)/g, '')
			+ (state === 'ok' ? '' : ' ' + state);
		s.textContent = text;
	});
}

addEventListener('online', sync);

// ---------- connect ----------

// The admin's 6 digit setup code is traded for the key of this device,
// once; the key stays in localStorage.
$('#connect-code').addEventListener('input', e => {
	e.target.value = e.target.value.replace(/\D/g, '').slice(0, 6);
});

$('#connect-form').addEventListener('submit', async e => {
	e.preventDefault();
	const code = $('#connect-code').value.trim();
	const err = $('#connect-error');
	err.hidden = true;
	try {
		const { key } = await (await api('POST', '/device/pair', { code })).json();
		localStorage.setItem(KEY, key);
		$('#connect-code').value = '';
		await refreshPlayers().catch(() => {});
		show('home');
		sync();
		if (!load()) resumeFromServer().catch(() => {});
	} catch (e2) {
		err.textContent = e2.status ? e2.message : `No connection: ${e2.message}`;
		err.hidden = false;
	}
});

// ---------- stage ----------

// The Surface below gliss' bar, upright or turned: the layout follows
// the shape of the window
const PORTRAIT = { w: 1280, h: 1868 };
const LANDSCAPE = { w: 1920, h: 1228 };
let screenSize = PORTRAIT;

// zoom instead of a transform: the layout then snaps to whole pixels,
// so the keypad lines stay the same width everywhere
function fit() {
	const size = (screenSize = innerWidth > innerHeight ? LANDSCAPE : PORTRAIT);
	const s = Math.min(innerWidth / size.w, innerHeight / size.h);
	const stage = $('#stage');
	stage.classList.toggle('land', size === LANDSCAPE);
	const f = s * devicePixelRatio;
	stage.style.zoom = s;
	// start the stage on a whole device pixel too
	stage.style.marginLeft = `${Math.round((innerWidth / s - size.w) / 2 * f) / f}px`;
	stage.style.marginTop = `${Math.round((innerHeight / s - size.h) / 2 * f) / f}px`;
}
addEventListener('resize', () => {
	fit();
	if (match && !$('[data-screen="game"]').hidden) renderPad();
	// the title's size depends on the shape
	if (match?.won && !$('[data-screen="won"]').hidden) showWon();
});
fit();

function show(name) {
	document.querySelectorAll('.screen').forEach(s => (s.hidden = s.dataset.screen !== name));
	if (name === 'home') renderHome();
	if (name === 'players') renderPlayers();
	if (name === 'order') renderOrder();
	renderSync();
}

document.querySelectorAll('[data-go]').forEach(b => b.addEventListener('click', () => show(b.dataset.go)));

// ---------- home ----------

function renderHome() {
	const cur = load();
	const r = $('#resume');
	r.hidden = !cur;
	if (!cur) return;
	const m = cur.match;
	// up to three players by name, more as a count, so the pill stays short
	const n = m.order.length;
	const faces = m.order.slice(0, 4)
		.map(id => `<span class="face">${face(id)}</span>`).join('')
		+ (n > 4 ? `<span class="face more">+${n - 4}</span>` : '');
	const sub = n <= 3
		? m.order.map(id => `${esc(person(id).name)} ${m.scores[id]}`).join(' · ')
		: `${n} players · ${esc(person(m.order[m.cur]).name)} to throw`;
	r.innerHTML = `<span class="faces">${faces}</span>
		<span class="resume-text">Leg ${m.leg} running<small>${sub}</small></span>
		<span class="go">Continue</span>`;
}

$('#resume').addEventListener('click', () => {
	({ match, rec, history } = load());
	mod = null;
	if (match.won) return showWon();
	show('game');
	renderGame();
});

// Without a match here (a new browser, cleared storage) the server's open
// match of this device is the one to go on with: the office always has
// wifi. New inputs go to the same match. When a game was started before
// it came, it ends like a match left for later.
async function resumeFromServer() {
	const open = await (await api('GET', '/device/matches/open')).json();
	// ended or deleted here, the server doesn't know yet
	const box = loadJson(OUTBOX, emptyOutbox());
	if (!open || box.matches[open.id] || box.deletes.includes(open.id)) return;
	const cur = load();
	if (cur?.rec.id === open.id) return;
	const players = open.players.map(p => (p.user !== undefined ? 'u' + p.user : 'g' + p.guest.id));
	// the names of its guests, the players might not have them yet
	const data = loadJson(PLAYERS, { users: [], guests: [] });
	for (const p of open.players) {
		if (p.guest && !data.guests.some(g => g.id === p.guest.id)) data.guests.push(p.guest);
	}
	saveJson(PLAYERS, data);
	setPeople(data);
	const r = {
		id: open.id,
		rev: 0,
		startedAt: open.startedAt,
		settings: open.settings,
		players,
		inputs: open.inputs.map(({ receivedAt: _, ...input }) => input),
	};
	if (!rebuild(r)) return;
	if (cur) return record(r, { kind: 'end' });
	saveJson(CURRENT, { rec: r });
	if (!$('[data-screen="home"]').hidden) renderHome();
}

// a new game starts with nobody picked
document.querySelectorAll('.circle').forEach(t => t.addEventListener('click', () => {
	setup.mode = +t.dataset.mode;
	setup.order = [];
	show('players');
}));

// ---------- players ----------

const setup = { mode: 501, order: [] };
const ARROW_UP = '<svg viewBox="0 0 24 24"><path d="M11 20V7.8l-5.6 5.6L4 12l8-8 8 8-1.4 1.4L13 7.8V20z"/></svg>';
const ARROW_DOWN = '<svg viewBox="0 0 24 24"><path d="M13 4v12.2l5.6-5.6L20 12l-8 8-8-8 1.4-1.4 5.6 5.6V4z"/></svg>';

function renderPlayers() {
	$('#players-mode').textContent = `${setup.mode} · ${setup.mode === 501 ? 'Double-Out' : 'Single-Out'}`;
	const grid = $('#grid');
	grid.innerHTML = '';
	for (const p of people) {
		const on = setup.order.includes(p.id);
		const b = el('button', 'pick' + (on ? ' on' : ''));
		// picked: the place in the order as a sticker
		const no = on ? `<span class="pick-no">${setup.order.indexOf(p.id) + 1}</span>` : '';
		b.innerHTML = `${no}<div class="pick-face">${face(p.id)}</div><span class="pick-name">${esc(p.name)}</span>`;
		b.addEventListener('click', () => {
			if (on) setup.order.splice(setup.order.indexOf(p.id), 1);
			else if (setup.order.length < MAX) setup.order.push(p.id);
			renderPlayers();
		});
		grid.appendChild(b);
	}
	const g = el('button', 'pick add', '<div class="pick-face"><span class="gface">+</span></div>'
		+ '<span class="pick-name">Guest</span>');
	g.addEventListener('click', askGuest);
	grid.appendChild(g);
	const n = setup.order.length;
	const next = $('#players-next');
	next.disabled = n === 0;
	next.textContent = n === 0 ? 'Tap the players' : n === 1 ? 'Game on' : `Next · ${n} players`;
}

// a guest has no login, only a name; the server learns it with the sync
function askGuest() {
	$('#sheet').innerHTML = `
		<h2>New guest</h2>
		<form id="guest-form" class="connect-form" style="padding: 0">
			<input class="field" id="guest-name" maxlength="40" autocomplete="off" placeholder="Name">
			<div class="btn-row">
				<button class="btn" type="button" id="guest-cancel">Cancel</button>
				<button class="btn primary" type="submit" style="height: 120px">Add</button>
			</div>
		</form>`;
	$('#overlay').classList.add('top');
	$('#overlay').hidden = false;
	$('#guest-name').focus();
	$('#guest-cancel').addEventListener('click', closeSheet);
	$('#guest-form').addEventListener('submit', e => {
		e.preventDefault();
		const name = $('#guest-name').value.trim();
		if (!name) return;
		const guest = { id: uuid(), name };
		localGuests.set(guest.id, guest);
		const data = loadJson(PLAYERS, { users: [], guests: [] });
		data.guests.push(guest);
		saveJson(PLAYERS, data);
		setPeople(data);
		queue(box => box.guests.push(guest));
		if (setup.order.length < MAX) setup.order.push('g' + guest.id);
		closeSheet();
		renderPlayers();
	});
}

// one player needs no order
$('#players-next').addEventListener('click', () => {
	if (setup.order.length === 1) startMatch();
	else show('order');
});

// ---------- Reihenfolge ----------

function renderOrder() {
	const list = $('#order-list');
	const n = setup.order.length;
	list.className = `order-list n${n}`;
	list.innerHTML = '';
	setup.order.forEach((id, i) => {
		const row = el('div', 'row');
		row.innerHTML = `
			<span class="row-no">${i + 1}</span>
			<div class="row-face">${face(id)}</div>
			<div class="row-name">${esc(person(id).name)}${i === 0 ? '<small>starts</small>' : ''}</div>
			<div class="row-arrows">
				<button class="arrow" aria-label="Up" ${i === 0 ? 'disabled' : ''}>${ARROW_UP}</button>
				<button class="arrow" aria-label="Down" ${i === n - 1 ? 'disabled' : ''}>${ARROW_DOWN}</button>
			</div>`;
		const [up, down] = row.querySelectorAll('.arrow');
		up.addEventListener('click', () => move(i, -1));
		down.addEventListener('click', () => move(i, 1));
		list.appendChild(row);
	});
	$('#start').innerHTML = `Game on<small>${esc(person(setup.order[0]).name)} starts</small>`;
}

function move(i, d) {
	const a = setup.order;
	[a[i], a[i + d]] = [a[i + d], a[i]];
	renderOrder();
}

$('#start').addEventListener('click', startMatch);

function startMatch() {
	// a match left for later and not continued: it ends with what it has
	const prev = load();
	if (prev) record(prev.rec, { kind: 'end' });
	const order = [...setup.order];
	match = newMatch(setup.mode, setup.mode === 501, order);
	rec = {
		id: uuid(),
		rev: 0,
		startedAt: Date.now(),
		settings: { game: 'x01', start: setup.mode, doubleOut: setup.mode === 501 },
		players: order,
		inputs: [],
	};
	history = [];
	mod = null;
	queueMatch(rec);
	save();
	show('game');
	renderGame();
}

// ---------- match ----------

// what the screens show; undo goes back to a copy of it
let match = null;
// the log for the server, undo doesn't touch it: it gets an undo entry
let rec = null;
let history = [];
let mod = null; // 'D' | 'T' | null, set before the number (Figma)
let locked = false;

// Only the log is kept: the state and undo come back from it, after
// "Continue later" or a reload too
function save() { saveJson(CURRENT, { rec }); }
function load() {
	const r = loadJson(CURRENT, null)?.rec;
	const built = r && rebuild(r);
	return built ? { match: built.m, rec: r, history: built.hist } : null;
}
function forget() { localStorage.removeItem(CURRENT); }

// every input is kept right away, a reload in the pause loses nothing
function record(r, input) {
	r.inputs.push({ ...input, at: Date.now() });
	r.rev++;
	queueMatch(r);
	if (r === rec) save();
}

const player = () => match.order[match.cur];
const visitSum = (m = match) => m.darts.reduce((s, d) => s + d.pts, 0);
const avg = (p, d) => (d ? (p / d) * 3 : 0).toFixed(1);
// checkouts per dart at a finish, a dash without such a dart
const percent = (n, of) => (of ? `${Math.round((n / of) * 100)}%` : '–');

function dartLabel(d) {
	if (d.pts === 0) return '0';
	if (d.v === 25) return d.m === 'D' ? 'Bull' : '25';
	return (d.m || '') + d.v;
}

// The state changes of a match, without the screens: the game uses them
// and rebuild() plays the inputs of a match from the server with them.

function newMatch(start, doubleOut, order) {
	const stat = () => ({ points: 0, darts: 0, high: 0, tons: 0, tries: 0, outs: 0, legPoints: 0, legDarts: 0, legHigh: 0, legTries: 0 });
	return {
		mode: start,
		doubleOut,
		order,
		leg: 1,
		round: 1,
		starter: 0,
		cur: 0,
		darts: [],
		scores: Object.fromEntries(order.map(id => [id, start])),
		legs: Object.fromEntries(order.map(id => [id, 0])),
		stats: Object.fromEntries(order.map(id => [id, stat()])),
		// the leg just won: { id, finish, darts }, until the next leg
		won: null,
	};
}

// a dart of the thrower: 'next', 'visit' (the third), 'bust' or 'won'
function addDart(m, v, mult) {
	const d = { v, m: mult === 2 ? 'D' : mult === 3 ? 'T' : null, pts: v * mult };
	m.darts.push(d);
	const rest = m.scores[m.order[m.cur]] - visitSum(m);
	if (rest < 0 || (m.doubleOut && rest === 1) || (rest === 0 && m.doubleOut && d.m !== 'D')) {
		d.bust = true;
		return 'bust';
	}
	if (rest === 0) return 'won';
	return m.darts.length === 3 ? 'visit' : 'next';
}

// one dart could finish, like finishable_with_one in core
function finishable(rest, doubleOut) {
	if (rest === 50 || (rest <= 40 && rest % 2 === 0)) return true;
	return !doubleOut && (rest <= 20 || rest === 25 || (rest <= 60 && rest % 3 === 0));
}

// before the visit is taken from the score
function count(m, id, bust) {
	const st = m.stats[id];
	const sum = visitSum(m);
	let rest = m.scores[id];
	for (const d of m.darts) {
		if (finishable(rest, m.doubleOut)) {
			st.tries++;
			st.legTries++;
		}
		rest -= d.pts;
	}
	st.darts += m.darts.length;
	st.legDarts += m.darts.length;
	if (bust) return;
	st.points += sum;
	st.legPoints += sum;
	st.high = Math.max(st.high, sum);
	st.legHigh = Math.max(st.legHigh, sum);
	if (sum >= 100) st.tons++;
}

// the visit counts, the board moves on with advance()
function scoreVisit(m, bust) {
	const id = m.order[m.cur];
	count(m, id, bust);
	if (!bust) m.scores[id] -= visitSum(m);
}

function advance(m) {
	m.darts = [];
	m.cur = (m.cur + 1) % m.order.length;
	if (m.cur === m.starter) m.round++;
}

function legWon(m) {
	const id = m.order[m.cur];
	m.won = { id, finish: m.scores[id], darts: m.darts.map(dartLabel) };
	count(m, id, false);
	m.stats[id].outs++;
	m.scores[id] = 0;
	m.darts = [];
	m.legs[id]++;
}

function startNextLeg(m) {
	m.leg++;
	m.starter = (m.starter + 1) % m.order.length;
	m.cur = m.starter;
	m.round = 1;
	m.darts = [];
	m.won = null;
	for (const id of m.order) {
		m.scores[id] = m.mode;
		Object.assign(m.stats[id], { legPoints: 0, legDarts: 0, legHigh: 0, legTries: 0 });
	}
}

// the state and the undo history after the inputs of a match, null when
// it ended
function rebuild(r) {
	let m = newMatch(r.settings.start, r.settings.doubleOut, r.players);
	let hist = [];
	for (const input of r.inputs) {
		if (input.kind === 'dart') {
			hist.push(JSON.stringify(m));
			const res = addDart(m, input.segment, input.mult);
			if (res === 'won') legWon(m);
			else if (res !== 'next') {
				scoreVisit(m, res === 'bust');
				advance(m);
			}
		} else if (input.kind === 'undo') {
			if (hist.length) m = JSON.parse(hist.pop());
		} else if (input.kind === 'nextLeg') {
			startNextLeg(m);
			hist = [];
		} else if (input.kind === 'end') {
			return null;
		}
	}
	return { m, hist };
}

function throwDart(v) {
	if (locked) return;
	// there is no triple bull, the keys are greyed out
	if ((v === 25 || v === 50) && mod === 'T') return;
	let mult = v === 50 ? 2 : mod === 'D' ? 2 : mod === 'T' ? 3 : 1;
	if (v === 50) v = 25;
	if (v === 0) mult = 1;

	history.push(JSON.stringify(match));
	const res = addDart(match, v, mult);
	mod = null;
	record(rec, { kind: 'dart', segment: v, mult });

	if (res === 'bust' || res === 'visit') {
		endVisit(res === 'bust');
	} else if (res === 'won') {
		winLeg();
	} else {
		renderGame();
	}
}

function endVisit(bust) {
	const sum = visitSum();
	scoreVisit(match, bust);

	// half a second to see the visit, the board shows that it moves on
	locked = true;
	renderGame();
	if (bust) burst('Bust!');
	else if (sum >= 100) burst(sum, 'ton');

	const m = match;
	setTimeout(() => {
		locked = false;
		// left or ended in the pause: nothing to move on
		if (match !== m) return;
		advance(m);
		renderGame();
	}, SWITCH_MS);
}

function winLeg() {
	legWon(match);
	showWon();
}

function showWon() {
	const { id, finish, darts } = match.won;
	show('won');
	renderWon(id, finish, darts);
}

function nextLeg() {
	record(rec, { kind: 'nextLeg' });
	startNextLeg(match);
	history = [];
	show('game');
	renderGame();
}

// the top right key: takes back the last number entered
function undo() {
	if (locked || !history.length) return;
	record(rec, { kind: 'undo' });
	match = JSON.parse(history.pop());
	mod = null;
	show('game');
	renderGame();
}

// ---------- checkout suggestion ----------

const SINGLES = [...Array.from({ length: 20 }, (_, i) => ({ l: `${20 - i}`, p: 20 - i })), { l: '25', p: 25 }];
const TRIPLES = Array.from({ length: 20 }, (_, i) => ({ l: `T${20 - i}`, p: 3 * (20 - i) }));
const DOUBLES = [20, 16, 18, 12, 10, 8, 19, 17, 14, 15, 13, 11, 9, 7, 6, 5, 4, 3, 2, 1]
	.map(n => ({ l: `D${n}`, p: 2 * n })).concat({ l: 'Bull', p: 50 });
const ANY = [...TRIPLES, ...SINGLES, ...DOUBLES];
const SETUP = [...SINGLES, ...TRIPLES, ...DOUBLES];

// single-out: any dart finishes, highest first
const BY_POINTS = [...SINGLES, ...TRIPLES, ...DOUBLES].sort((a, b) => b.p - a.p);

function singleOut(rest, left) {
	if (left === 0) return null;
	const one = BY_POINTS.find(t => t.p === rest);
	if (one) return [one.l];
	for (const a of BY_POINTS) {
		if (a.p >= rest) continue;
		const r = singleOut(rest - a.p, left - 1);
		if (r) return [a.l, ...r];
	}
	return null;
}

function checkout(rest, left, doubleOut) {
	if (rest <= 0 || rest > 180 || left === 0) return null;
	if (!doubleOut) return singleOut(rest, left);
	const fin = DOUBLES;
	const one = fin.find(t => t.p === rest);
	if (one) return [one.l];
	const two = r => {
		let best = null, bestCost = Infinity;
		fin.forEach((f, fi) => {
			const si = SETUP.findIndex(t => t.p === r - f.p);
			if (si >= 0 && si + fi < bestCost) {
				bestCost = si + fi;
				best = [SETUP[si].l, f.l];
			}
		});
		return best;
	};
	if (left >= 2) {
		const b = two(rest);
		if (b) return b;
	}
	if (left >= 3) {
		for (const a of ANY) {
			const r = rest - a.p;
			if (r <= 1) continue;
			const b = two(r);
			if (b) return [a.l, ...b];
		}
	}
	return null;
}

// ---------- game ----------

function renderGame() {
	const m = match;
	$('#game-title').innerHTML = `Leg ${m.leg} <span>· Round ${m.round}</span>`;
	$('#game-tag').textContent = m.doubleOut ? '501 Double-Out' : '301 Single-Out';

	const n = m.order.length;
	const legs = id => '<span class="legs">' + '<i></i>'.repeat(m.legs[id]) + '</span>';

	// the thrower
	const id = player();
	const st = m.stats[id];
	const bust = m.darts.some(d => d.bust);
	// during the pause the visit is already off the score
	const rest = bust || locked ? m.scores[id] : m.scores[id] - visitSum();
	const route = !bust && !locked ? checkout(rest, 3 - m.darts.length, m.doubleOut) : null;
	let throws = '';
	for (let t = 0; t < 3; t++) {
		const d = m.darts[t];
		const r = !d && route ? route[t - m.darts.length] : null;
		throws += d
			? `<div class="throw ${d.bust ? 'bust' : 'hit'}">${dartLabel(d)}</div>`
			: r ? `<div class="throw route">${r}<small>Checkout</small></div>`
				: `<div class="throw">${t + 1}</div>`;
	}
	let html = `<div class="thrower">
		<div class="thrower-head"><div class="face">${face(id)}</div><div>
			<div class="thrower-name">${esc(person(id).name)}</div>
			<div class="thrower-meta">Ø ${avg(st.legPoints, st.legDarts)} · ${st.legDarts} darts ${legs(id)}</div>
		</div></div>
		<div class="thrower-rest n${bust ? ' bust' : ''}">${rest}</div>
		<div class="throws">${throws}<div class="throw-sum"><b>${visitSum()}</b><small>Visit</small></div></div>
	</div>`;

	// the others on the right, in throwing order
	if (n > 1) {
		html += `<div class="waiting n${Math.min(n - 1, 3)}">`;
		// with more than four waiting, the last row sums up the rest
		const rows = n - 1 > 4 ? 3 : n - 1;
		for (let k = 1; k <= rows; k++) {
			const oid = m.order[(m.cur + k) % n];
			const label = k === 1 ? '<div class="next-label">Next up</div>' : '';
			html += n === 2
				? `<div class="next solo">${label}<div class="face">${face(oid)}</div>
					<div class="next-name">${esc(person(oid).name)}</div>
					<div class="next-rest n">${m.scores[oid]}</div>${legs(oid)}</div>`
				: `<div class="next">${label}<div class="face">${face(oid)}</div><div class="next-text">
					<div class="next-name">${esc(person(oid).name)}</div>${legs(oid)}
					</div><div class="next-rest n">${m.scores[oid]}</div></div>`;
		}
		if (rows < n - 1) {
			html += '<div class="next rest">';
			for (let k = rows + 1; k < n; k++) {
				const oid = m.order[(m.cur + k) % n];
				html += `<span class="rest-one"><span class="face">${face(oid)}</span><b class="n">${m.scores[oid]}</b></span>`;
			}
			html += '</div>';
		}
		html += '</div>';
	}
	const board = $('#board');
	board.classList.toggle('many', n > 2);
	board.classList.toggle('switching', locked);
	board.classList.toggle('solo', n === 1);
	board.innerHTML = html;
	renderPad();
}

// Figma keypad: 1-20 in four columns, side column undo / 0 / 25 / 50,
// Double | Triple across the bottom, each half the width
// Upright it takes the lower part of the screen, turned the right part
const PAD = {
	line: 14,
	margin: 20,
	rows: [1, 1, 1, 1, 1, 1.08],
	portrait: { x: 0, y: 706 },
	landscape: { x: 880, y: 0 },
};

// key edges in whole device pixels: col/row are [start, end) in grid cells
function padLayout() {
	const f = (parseFloat($('#stage').style.zoom) || 1) * devicePixelRatio;
	const m = Math.round(PAD.margin * f);
	const size = screenSize;
	const at = size === LANDSCAPE ? PAD.landscape : PAD.portrait;
	const left = Math.round(at.x * f);
	const top = Math.round(at.y * f);
	$('#pad').style.left = `${left / f}px`;
	$('#pad').style.top = `${top / f}px`;
	const line = Math.max(1, Math.round(PAD.line * f));
	// the keys inside a margin, the last edge W is the right end of the keys
	const W = Math.round(size.w * f) - left - m;
	const H = Math.round(size.h * f) - top - 2 * m;
	// five equal key columns, each followed by a gap (the last one outside)
	const xs = [0, 1, 2, 3, 4, 5].map(i => m + Math.round(i * (W - m + line) / 5));
	const units = PAD.rows.reduce((a, b) => a + b, 0);
	let acc = 0;
	const ys = [m];
	for (const r of PAD.rows) {
		acc += r;
		ys.push(m + Math.round(acc * (H + line) / units));
	}
	const mid = m + Math.round((W - m + line) / 2);
	return { f, xs, ys, line, mid, W, m };
}

function renderPad() {
	const pad = $('#pad');
	pad.className = 'pad' + (mod === 'D' ? ' double' : mod === 'T' ? ' triple' : '') + (locked ? ' switching' : '');
	pad.innerHTML = '';
	const L = padLayout();
	const place = (b, x0, x1, y0, y1) => {
		b.style.left = `${x0 / L.f}px`;
		b.style.width = `${(x1 - x0) / L.f}px`;
		b.style.top = `${y0 / L.f}px`;
		b.style.height = `${(y1 - y0) / L.f}px`;
	};
	// a key over columns c0..c1 and rows r0..r1 (inclusive)
	const key = (cls, html, fn, c0, c1, r0, r1) => {
		const b = el('button', 'key ' + cls, html);
		place(b, L.xs[c0], Math.min(L.xs[c1 + 1] - L.line, L.W), L.ys[r0], L.ys[r1 + 1] - L.line);
		b.addEventListener('click', fn);
		pad.appendChild(b);
		return b;
	};
	for (let v = 1; v <= 20; v++) {
		const r = Math.floor((v - 1) / 4);
		const c = (v - 1) % 4;
		key('num', mod ? `${v}<small>${mod}${v}</small>` : v, () => throwDart(v), c, c, r, r);
	}
	key('side undo', `${UNDO}<small>UNDO</small>`, undo, 4, 4, 0, 1).disabled = !history.length;
	key('side', '0', () => throwDart(0), 4, 4, 2, 2);
	key('side', mod === 'D' ? '25<small>= BULL</small>' : '25', () => throwDart(25), 4, 4, 3, 3).disabled = mod === 'T';
	key('side', '50', () => throwDart(50), 4, 4, 4, 4).disabled = mod === 'T';
	const toggle = m => () => {
		if (locked) return;
		mod = mod === m ? null : m;
		renderPad();
	};
	const bottom = L.ys[6] - L.line;
	const dbl = el('button', 'key mod double' + (mod === 'D' ? ' on' : ''), 'Double');
	place(dbl, L.m, L.mid - L.line, L.ys[5], bottom);
	dbl.addEventListener('click', toggle('D'));
	const tpl = el('button', 'key mod triple' + (mod === 'T' ? ' on' : ''), 'Triple');
	place(tpl, L.mid, L.W, L.ys[5], bottom);
	tpl.addEventListener('click', toggle('T'));
	pad.append(dbl, tpl);
}

let burstTimer;
function burst(text, cls = '') {
	const b = $('#burst');
	b.className = 'burst ' + cls;
	b.textContent = text;
	b.hidden = false;
	b.style.animation = 'none';
	b.offsetHeight;
	b.style.animation = '';
	clearTimeout(burstTimer);
	burstTimer = setTimeout(() => (b.hidden = true), 1000);
}

// ---------- leg won ----------

function table() {
	const lead = Math.max(...match.order.map(id => match.legs[id]));
	const rows = match.order.map(id => {
		const st = match.stats[id];
		const won = match.legs[id];
		return `<tr><td>${esc(person(id).name)}</td>
			<td class="${won === lead && lead ? 'lead' : ''}">${won}</td>
			<td>${avg(st.points, st.darts)}</td><td>${st.high}</td>
			<td>${st.tons}</td><td>${percent(st.outs, st.tries)}</td></tr>`;
	}).join('');
	return `<table class="table"><tr><th>Player</th><th>Legs</th>
		<th>Ø Game</th><th>Best</th><th>100+</th><th>Out</th></tr>${rows}</table>`;
}

function renderWon(id, finish, darts) {
	const st = match.stats[id];
	const next = esc(person(match.order[(match.starter + 1) % match.order.length]).name);
	// five and more players: smaller, so the table fits
	$('#won').classList.toggle('many', match.order.length > 4);
	// two groups: one below the other upright, side by side turned
	$('#won').innerHTML = `<div class="won-main">
		<div class="won-face">${face(id)}</div>
		<div class="won-stamp">Leg ${match.leg}!</div>
		<div class="won-title">${esc(person(id).name)} checks out ${finish}</div>
		<div class="won-sub">with ${darts.join(' · ')}</div>
		</div><div class="won-side">
		<div class="facts">
			<div class="fact"><b>${st.legDarts}</b><small>Darts</small></div>
			<div class="fact"><b>${avg(st.legPoints, st.legDarts)}</b><small>Ø Leg</small></div>
			<div class="fact"><b>${st.legHigh}</b><small>Best visit</small></div>
			<div class="fact"><b>${percent(1, st.legTries)}</b><small>Checkout</small></div>
		</div>
		${match.order.length > 1 ? table() : ''}
		<div class="won-actions">
			<button class="btn primary" id="next-leg">Next leg · ${next} starts</button>
			<div class="btn-row">
				<button class="btn" id="won-undo">Undo</button>
				<button class="btn" id="won-quit">End game</button>
			</div>
		</div></div>`;
	// a long name turned: smaller, it stays on one line (like the native
	// app); upright it wraps
	const title = $('#won .won-title');
	const room = title.parentElement.clientWidth;
	if (screenSize === LANDSCAPE && title.scrollWidth > room) {
		const size = parseFloat(getComputedStyle(title).fontSize);
		title.style.fontSize = `${size * room / title.scrollWidth}px`;
	}
	$('#next-leg').addEventListener('click', nextLeg);
	$('#won-undo').addEventListener('click', undo);
	$('#won-quit').addEventListener('click', endMatch);
}

// ---------- leaving a game ----------

// the results stay, on the server too
function endMatch() {
	record(rec, { kind: 'end' });
	forget();
	match = rec = null;
	show('home');
}

function closeSheet() {
	$('#overlay').hidden = true;
	$('#overlay').classList.remove('top');
}

$('#overlay').addEventListener('click', e => {
	if (e.target.id === 'overlay') closeSheet();
});

// once a leg was won the match counts, it can only be ended (the server
// refuses to delete it too)
const deletable = () => !match.order.some(id => match.legs[id] > 0);

$('#leave').addEventListener('click', () => {
	$('#sheet').innerHTML = `
		<h2>Leave the game?</h2>
		<div class="sheet-main">
			<p class="sub">Leg ${match.leg} · Round ${match.round}</p>
			${table()}
		</div>
		<div class="sheet-actions">
		<button class="btn primary" id="stay">Keep playing</button>
		<div class="btn-row">
			<button class="btn" id="later">Continue later</button>
			<button class="btn" id="end">End and save</button>
		</div>
		${deletable() ? '<button class="btn end" id="delete">Delete game</button>' : ''}
		</div>`;
	$('#overlay').hidden = false;
	$('#stay').addEventListener('click', closeSheet);
	$('#later').addEventListener('click', () => { closeSheet(); show('home'); });
	$('#end').addEventListener('click', () => { closeSheet(); endMatch(); });
	$('#delete')?.addEventListener('click', e => {
		const b = e.currentTarget;
		if (!b.classList.contains('confirm')) {
			b.classList.add('confirm');
			b.textContent = 'Really? The results will be gone';
			return;
		}
		closeSheet();
		queueDelete(rec.id);
		forget();
		match = rec = null;
		show('home');
	});
});

// ---------- start ----------

setPeople(loadJson(PLAYERS, { users: [], guests: [] }));
if (!localStorage.getItem(KEY)) {
	show('connect');
} else {
	show('home');
	refreshPlayers().then(() => !$('[data-screen="home"]').hidden && renderHome()).catch(() => {});
	sync();
	if (!load()) resumeFromServer().catch(() => {});
}
// new users and portraits from the webui
setInterval(() => localStorage.getItem(KEY) && refreshPlayers().catch(() => {}), 5 * 60_000);
