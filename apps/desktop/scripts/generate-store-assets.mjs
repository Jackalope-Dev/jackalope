import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { Resvg } from '@resvg/resvg-js';

const [destination, mode] = process.argv.slice(2);
if (!destination) throw new Error('Provide the MSIX Assets directory, or a folder and --listing.');
mkdirSync(destination, { recursive: true });
const icon = readFileSync(new URL('../src-tauri/icons/source-icon.svg', import.meta.url), 'utf8');
const write = (svg, name, width) => {
  const png = new Resvg(svg, { fitTo: { mode: 'width', value: width } }).render().asPng();
  writeFileSync(resolve(destination, `${name}.png`), png);
};

if (mode === '--listing') {
  // Partner Center's Store logos: the store crops and rounds them itself, so the plate runs to
  // every edge and carries no wordmark (the listing already shows the name beside it).
  const mark = icon.match(/<g fill=[\s\S]*<\/g>/)?.[0];
  if (!mark) throw new Error('source-icon.svg has no mark group.');
  const plate = (x, y, width, height) =>
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${x} ${y} ${width} ${height}"><rect x="${x}" y="${y}" width="${width}" height="${height}" fill="#1d1a18"/>${mark}</svg>`;
  // The mark's own 128-unit box, widened so it fills about 70% of a square.
  const square = plate(16, -12, 146, 146);
  write(square, 'store-logo-1x1-300', 300);
  write(square, 'store-box-art-1x1-1080', 1080);
  write(square, 'store-box-art-1x1-2160', 2160);
  write(plate(16, -51, 146, 219), 'store-poster-2x3-720x1080', 720);
  write(plate(16, -51, 146, 219), 'store-poster-2x3-1440x2160', 1440);
  process.exit(0);
}

for (const [name, size] of [
  ['StoreLogo', 50],
  ['Square44x44Logo', 44],
  ['Square150x150Logo', 150],
]) {
  write(icon, name, size);
  for (const scale of [200, 400]) write(icon, `${name}.scale-${scale}`, (size * scale) / 100);
}
for (const size of [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256]) {
  for (const form of ['', '_altform-unplated', '_altform-lightunplated']) {
    write(icon, `Square44x44Logo.targetsize-${size}${form}`, size);
  }
}
