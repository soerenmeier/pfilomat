const WEEKDAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
const MONTHS = [
	'Jan',
	'Feb',
	'Mar',
	'Apr',
	'May',
	'Jun',
	'Jul',
	'Aug',
	'Sep',
	'Oct',
	'Nov',
	'Dec',
];

const pad = (n: number) => String(n).padStart(2, '0');

/** milliseconds -> "Sat, 31 Oct 2026" */
export function formatDate(ms: number): string {
	const d = new Date(ms);
	return `${WEEKDAYS[d.getDay()]}, ${formatPlainDate(ms)}`;
}

/** milliseconds -> "Sat 12 Dec", "Sat 12 Dec 25" in another year */
export function formatDay(ms: number): string {
	const d = new Date(ms);
	const year =
		d.getFullYear() === new Date().getFullYear()
			? ''
			: ` ${pad(d.getFullYear() % 100)}`;
	return `${WEEKDAYS[d.getDay()]} ${formatShortDate(ms)}${year}`;
}

/** milliseconds -> "31 Oct 2026" */
export function formatPlainDate(ms: number): string {
	return `${formatShortDate(ms)} ${new Date(ms).getFullYear()}`;
}

/** n of all -> "12.5 %", none -> "–" */
export function share(n: number, all: number): string {
	return all > 0 ? `${((n / all) * 100).toFixed(1)} %` : '–';
}

/** milliseconds -> "20:15" */
export function formatTime(ms: number): string {
	const d = new Date(ms);
	return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** milliseconds -> "31 Oct" */
export function formatShortDate(ms: number): string {
	const d = new Date(ms);
	return `${d.getDate()} ${MONTHS[d.getMonth()]}`;
}

/** seconds -> "5 min ago", "yesterday", "31 Oct 2026" */
export function ago(secs: number | null): string {
	if (secs === null) return 'never';
	const diff = Date.now() / 1000 - secs;
	if (diff < 90) return 'just now';
	if (diff < 3600) return `${Math.round(diff / 60)} min ago`;
	if (diff < 24 * 3600) return `${Math.round(diff / 3600)} h ago`;
	if (diff < 2 * 24 * 3600) return 'yesterday';
	if (diff < 7 * 24 * 3600) return `${Math.floor(diff / 86400)} days ago`;
	return formatPlainDate(secs * 1000);
}

/** 61.53 -> "61.5", nothing thrown -> "–" */
export function avg(n: number, darts = 1): string {
	return darts > 0 ? n.toFixed(1) : '–';
}

/** 24.61 -> "24.6 %" */
export function percent(n: number, tries = 1): string {
	return tries > 0 ? `${n.toFixed(1)} %` : '–';
}

/** 0 -> "–" for things like the best finish */
export function orDash(n: number | null): string {
	return n ? String(n) : '–';
}

/** "Sören Meier" -> "SM", for faces without a portrait */
export function initials(name: string): string {
	const parts = name.trim().split(/\s+/).filter(Boolean);
	if (parts.length === 0) return '?';
	if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
	return (parts[0][0] + parts[parts.length - 1][0]).toUpperCase();
}
