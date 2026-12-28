// From a drawing to a file, in the browser: SVG to PNG, tiles, ZIP, download, or a form
// that takes it to the server.

/** Discord takes no more, for an emoji as for the icon of a role. */
export const HEAVIEST = 256 * 1024;

/** Not a `blob:` address, which the security policy refuses. */
export const addressOf = (svg) => `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;

export const contentOf = (blob) => new Promise((resolve, reject) => {
  const reader = new FileReader();
  reader.onload = () => resolve(String(reader.result));
  reader.onerror = () => reject(reader.error);
  reader.readAsDataURL(blob);
});
export const base64Of = async (blob) => (await contentOf(blob)).split(',')[1];

const canvasOf = (width, height) => Object.assign(document.createElement('canvas'), { width, height });

/** An image painted; `crossOrigin` for those of Discord to be read. */
export async function painted(address, width, height) {
  const image = Object.assign(new Image(), { crossOrigin: 'anonymous', src: address });
  await image.decode();
  const canvas = canvasOf(width, height);
  canvas.getContext('2d').drawImage(image, 0, 0, width, height);
  return canvas;
}

export async function pngOf(canvas) {
  const blob = await new Promise((resolve) => canvas.toBlob(resolve, 'image/png'));
  if (!blob) throw new Error('canvas');
  return blob;
}

/** Cut from left to right in squares of `side`. */
export function tilesOf(strip, count, side) {
  return Array.from({ length: count }, (_, at) => {
    const tile = canvasOf(side, side);
    tile.getContext('2d').drawImage(strip, at * side, 0, side, side, 0, 0, side, side);
    return tile;
  });
}

export function stripOf(tiles, side) {
  const strip = canvasOf(tiles.length * side, side);
  const context = strip.getContext('2d');
  tiles.forEach((tile, at) => context.drawImage(tile, at * side, 0));
  return strip;
}

export function widthOf(text, { font, weight, italic = false, size, letterSpacing = 0 }) {
  const context = canvasOf(1, 1).getContext('2d');
  context.font = `${italic ? 'italic ' : ''}${weight} ${size}px ${font}`;
  return context.measureText(text).width + letterSpacing * [...text].length;
}

export async function download(blob, name) {
  Object.assign(document.createElement('a'), { href: await contentOf(blob), download: name }).click();
}

/** Sends the form `studio_sent_drawing` of `root` called `name`, with `fields`: `{name:
 * value}`, or several values under a name. Ends once the server answered, with whether it
 * took them; what it says of it is told by `swapped_forms.js`. */
export function sendDrawn(root, name, fields) {
  const form = root.querySelector(`[data-sent-drawing="${name}"]`);
  const written = Object.entries(fields).flatMap(([field, values]) => [values].flat()
    .map((value) => Object.assign(document.createElement('input'), { type: 'hidden', name: field, value })));
  const drawn = form.querySelector('[data-drawn]');
  drawn.replaceChildren(...written);
  return new Promise((resolve) => {
    form.addEventListener('htmx:afterRequest', ({ detail }) => {
      drawn.replaceChildren();
      resolve(detail.successful);
    }, { once: true });
    form.requestSubmit();
  });
}

/* A ZIP without compression: a PNG already is. */
const CRC_TABLE = Uint32Array.from({ length: 256 }, (_, at) => {
  let value = at;
  for (let bit = 0; bit < 8; bit += 1) value = value & 1 ? 0xedb88320 ^ (value >>> 1) : value >>> 1;
  return value >>> 0;
});

function crcOf(data) {
  let value = 0xffffffff;
  for (const byte of data) value = CRC_TABLE[(value ^ byte) & 0xff] ^ (value >>> 8);
  return (value ^ 0xffffffff) >>> 0;
}

/** `fields`: `[offset, value, isLong]`. */
function header(size, fields) {
  const view = new DataView(new ArrayBuffer(size));
  for (const [offset, value, isLong] of fields) {
    if (isLong) view.setUint32(offset, value, true);
    else view.setUint16(offset, value, true);
  }
  return new Uint8Array(view.buffer);
}

const UTF8_NAMES = 0x0800;

/** `files`: `{name, blob}`. */
export async function zipOf(files) {
  const content = [];
  const index = [];
  let offset = 0;
  for (const { name, blob } of files) {
    const data = new Uint8Array(await blob.arrayBuffer());
    const written = new TextEncoder().encode(name);
    const crc = crcOf(data);
    content.push(header(30, [[0, 0x04034b50, true], [4, 20], [6, UTF8_NAMES], [14, crc, true], [18, data.length, true], [22, data.length, true], [26, written.length]]), written, data);
    index.push(header(46, [[0, 0x02014b50, true], [4, 20], [6, 20], [8, UTF8_NAMES], [16, crc, true], [20, data.length, true], [24, data.length, true], [28, written.length], [42, offset, true]]), written);
    offset += 30 + written.length + data.length;
  }
  const indexSize = index.reduce((size, part) => size + part.length, 0);
  const end = header(22, [[0, 0x06054b50, true], [8, files.length], [10, files.length], [12, indexSize, true], [16, offset, true]]);
  return new Blob([...content, ...index, end], { type: 'application/zip' });
}
