// A sticker: images and texts laid freely on a transparent square, of the size Discord
// expects. The first layer is the lowest.
import { widthOf } from 'kotbo/studio-image-files';
import { escapeXml } from 'kotbo/studio-role-icon-drawing';

export const STICKER_SIZE = 320;
const FONT = "'Trebuchet MS', Arial, sans-serif";

let made = 0;
export const newStickerId = () => `l${Date.now().toString(36)}${made++}`;

/** `x` and `y`: its center; `color2`: the bottom of a gradient, or none; `shadow`: its color,
    or none; `src`, `w` and `h`: those of an image. */
export const newStickerLayer = (kind, more = {}) => ({
  id: newStickerId(),
  kind,
  x: STICKER_SIZE / 2,
  y: STICKER_SIZE / 2,
  rot: 0,
  opacity: 1,
  hidden: false,
  text: '',
  color: '#ffffff',
  outline: '#111827',
  size: 90,
  color2: '',
  shadow: '',
  blur: 0,
  src: '',
  w: 0,
  h: 0,
  ...more,
});

export const isDrawn = ({ hidden, kind, text, src }) => !hidden && (kind === 'text' ? text.trim() !== '' : src !== '');

/** The box around it, before it is turned. */
export function boundsOf({ kind, w, h, text, size }) {
  if (kind === 'image') return { w, h };
  return { w: widthOf(text.trim() || ' ', { font: FONT, weight: 800, size }) + size * 0.2, h: size * 1.2 };
}

function defsOf({ id, kind, color, color2, blur, shadow }) {
  const gradient = kind === 'text' && color2
    ? `<linearGradient id="g-${id}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${escapeXml(color)}"/><stop offset="1" stop-color="${escapeXml(color2)}"/></linearGradient>`
    : '';
  if (!blur && !shadow) return gradient;
  const blurred = blur > 0 ? `<feGaussianBlur stdDeviation="${blur}"/>` : '';
  const shaded = shadow ? `<feDropShadow dx="4" dy="4" stdDeviation="4" flood-color="${escapeXml(shadow)}" flood-opacity="0.8"/>` : '';
  return `${gradient}<filter id="f-${id}" x="-40%" y="-40%" width="180%" height="180%">${blurred}${shaded}</filter>`;
}

function bodyOf(layer) {
  const { id, kind, x, y, w, h, rot, opacity, size } = layer;
  const look = [
    rot ? `transform="rotate(${rot} ${x} ${y})"` : '',
    opacity < 1 ? `opacity="${opacity}"` : '',
    layer.blur > 0 || layer.shadow ? `filter="url(#f-${id})"` : '',
  ].join(' ');
  if (kind === 'image') return `<image href="${escapeXml(layer.src)}" x="${x - w / 2}" y="${y - h / 2}" width="${w}" height="${h}" preserveAspectRatio="none" ${look}/>`;
  const color = layer.color2 ? `url(#g-${id})` : escapeXml(layer.color);
  return `<text x="${x}" y="${y + size * 0.35}" text-anchor="middle" font-family="${FONT}" font-size="${size}" font-weight="800" fill="${color}" stroke="${escapeXml(layer.outline)}" stroke-width="${size * 0.18}" stroke-linejoin="round" paint-order="stroke" ${look}>${escapeXml(layer.text.trim())}</text>`;
}

export function stickerSvg(layers) {
  const drawn = layers.filter(isDrawn);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${STICKER_SIZE}" height="${STICKER_SIZE}" viewBox="0 0 ${STICKER_SIZE} ${STICKER_SIZE}"><defs>${drawn.map(defsOf).join('')}</defs>${drawn.map(bodyOf).join('')}</svg>`;
}
