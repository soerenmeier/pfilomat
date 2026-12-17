import { toDataUrl } from './avatar';

/** the longest side of an uploaded portrait */
const SIZE = 512;

/**
 * A picture as a square jpeg of at most 512px, cut from its middle, so
 * phone photos fit the 2 MB the server takes
 */
export async function squareJpeg(file: File): Promise<Blob> {
	const img = await loadImage(file);
	const side = Math.min(img.naturalWidth, img.naturalHeight);
	if (!side) throw new Error('Das Bild ist leer');
	const size = Math.min(SIZE, side);

	const canvas = document.createElement('canvas');
	canvas.width = size;
	canvas.height = size;
	const ctx = canvas.getContext('2d');
	if (!ctx) throw new Error('Der Browser kann keine Bilder verkleinern');
	ctx.imageSmoothingQuality = 'high';
	ctx.drawImage(
		img,
		(img.naturalWidth - side) / 2,
		(img.naturalHeight - side) / 2,
		side,
		side,
		0,
		0,
		size,
		size,
	);

	return await new Promise((resolve, reject) =>
		canvas.toBlob(
			b => (b ? resolve(b) : reject(new Error('Kein Bild'))),
			'image/jpeg',
			0.85,
		),
	);
}

async function loadImage(file: File): Promise<HTMLImageElement> {
	// a data url, the server only allows those (no blob:)
	const src = await toDataUrl(file);
	return new Promise((resolve, reject) => {
		const img = new Image();
		img.onload = () => resolve(img);
		img.onerror = () =>
			reject(new Error('Das Bild konnte nicht gelesen werden'));
		img.src = src;
	});
}
