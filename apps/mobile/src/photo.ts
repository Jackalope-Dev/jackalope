/** The longest side a photo keeps; enough to read a screenshot's text. */
const MAX_SIDE = 1800;
/**
 * The host accepts 4 MB and one relay message carries 4,000,000 characters, which is
 * 2.9 MB as base64; a photo is re-encoded smaller until it fits both.
 */
const MAX_BYTES = 2_900_000;

export interface Photo {
  /** JPEG bytes as base64, for the host. */
  data: string;
  /** A small data URL to show beside the message. */
  preview: string;
}

const scaled = (source: ImageBitmap, side: number) => {
  const ratio = Math.min(1, side / Math.max(source.width, source.height));
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(source.width * ratio));
  canvas.height = Math.max(1, Math.round(source.height * ratio));
  const context = canvas.getContext('2d');
  if (!context) throw new Error('This photo could not be prepared.');
  // JPEG has no transparency; screenshots with clear areas get white, not black.
  context.fillStyle = '#fff';
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.drawImage(source, 0, 0, canvas.width, canvas.height);
  return canvas;
};

/**
 * A chosen photo or screenshot as a bounded JPEG. Phone cameras produce far more pixels
 * than an agent needs, so it is scaled down and re-encoded here before it is sent.
 */
export async function preparePhoto(file: Blob): Promise<Photo> {
  if (!file.type.startsWith('image/')) throw new Error('Choose a photo or screenshot.');
  let source: ImageBitmap;
  try {
    source = await createImageBitmap(file);
  } catch {
    throw new Error('This photo could not be read. Try a screenshot or another photo.');
  }
  try {
    let data = '';
    for (const [side, quality] of [
      [MAX_SIDE, 0.85],
      [1400, 0.75],
      [1000, 0.65],
    ] as const) {
      data = scaled(source, side).toDataURL('image/jpeg', quality).split(',')[1] ?? '';
      if (data.length * 0.75 <= MAX_BYTES) break;
    }
    if (!data || data.length * 0.75 > MAX_BYTES)
      throw new Error('This photo is too large to send. Try a smaller one.');
    return { data, preview: scaled(source, 160).toDataURL('image/jpeg', 0.7) };
  } finally {
    source.close();
  }
}
