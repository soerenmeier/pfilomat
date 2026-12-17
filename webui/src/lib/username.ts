/** "Jürg Strauß" -> "juerg.strauss", only what the server takes */
export function suggestUsername(name: string): string {
	return (
		name
			// a typed ü may be u and two dots
			.normalize('NFC')
			.toLowerCase()
			.replace(/ä/g, 'ae')
			.replace(/ö/g, 'oe')
			.replace(/ü/g, 'ue')
			.replace(/ß/g, 'ss')
			// the other accents off: é -> e
			.normalize('NFD')
			.replace(/[\u0300-\u036f]/g, '')
			.trim()
			.replace(/\s+/g, '.')
			.replace(/[^a-z0-9._-]/g, '')
	);
}
