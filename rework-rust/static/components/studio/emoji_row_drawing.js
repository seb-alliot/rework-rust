// Emojis put side by side: Discord has none wider than a square, so that a word or a badge
// is a row of tiles sent in one go.
import { escapeXml, gradientDef, iconPaint, paint, shadowFilter, solid } from 'kotbo/studio-role-icon-drawing';

/** Shown at 48 pixels by Discord: sharp on a dense screen. */
export const TILE = 128;
/** More of them don't hold on a line of a message. */
const MOST_TILES = 12;

/** What Discord accepts: letters, digits and underscores. */
export const cleanName = (written) => written.normalize('NFD').replace(/\p{M}/gu, '').replace(/\W/g, '_').replace(/_+/g, '_').replace(/^_|_$/g, '');

/** `prefix_0`, `prefix_1`…, 32 characters at most. */
export function tileNames(prefix, count) {
  const base = (cleanName(prefix) || 'studio').slice(0, 28);
  return Array.from({ length: count }, (_, at) => `${base}_${at}`);
}

export const mentionsOf = (emojis) => emojis.map(({ animated, name, id }) => `<${animated ? 'a' : ''}:${name}:${id}>`).join('');

/* What each starts from. */
const usualShadow = () => ({ color: '#000000', opacity: 50, blur: 3, x: 0, y: 3 });

export const usualBadge = () => ({
  text: 'Kotbo.fr',
  font: 'Arial, sans-serif',
  weight: 700,
  italic: false,
  fill: solid('#ffffff'),
  shadow: false,
  shadowStyle: usualShadow(),
  uppercase: false,
  letterSpacing: 0,
  bgFill: solid('#5865f2'),
  radius: 100,
  cap: 'round',
  heightPct: 74,
  borderColor: '#ffffff',
  borderWidth: 0,
  icon: { enabled: true, name: 'badge-check', fill: solid('#ffffff'), position: 'left', filled: false },
});

/** As the tag of a server: a small dark pill, a colored icon, four letters. */
export const tagBadge = () => ({
  ...usualBadge(),
  text: 'JAAJ',
  uppercase: true,
  radius: 30,
  bgFill: solid('#1f2330'),
  fill: solid('#ffffff'),
  icon: { enabled: true, name: 'gem', fill: solid('#5b8cff'), position: 'left', filled: true },
});

export const usualLetters = () => ({
  text: 'Kotbo',
  font: 'Arial, sans-serif',
  weight: 900,
  italic: false,
  fill: { mode: 'gradient', a: '#5865f2', b: '#eb459e', angle: 90 },
  shadow: false,
  shadowStyle: usualShadow(),
  outlineColor: '#000000',
  outlineWidth: 0,
  bgEnabled: false,
  bgFill: solid('#1e1f22'),
  sizePct: 80,
});

/* The drawing. */
const textLook = ({ font, weight, italic }, size) =>
  `font-family="${escapeXml(font)}" font-weight="${weight}" font-style="${italic ? 'italic' : 'normal'}" font-size="${size}"`;

function badgePath(cap, w, top, h, radius) {
  const bottom = top + h;
  const middle = top + h / 2;
  const n = h * 0.4;
  if (cap === 'chevron') return `M${n} ${top}H${w - n}L${w} ${middle}L${w - n} ${bottom}H${n}L0 ${middle}Z`;
  if (cap === 'arrow') return `M0 ${top}H${w - n}L${w} ${middle}L${w - n} ${bottom}H0Z`;
  if (cap === 'notch') return `M0 ${top}H${w}L${w - n} ${middle}L${w} ${bottom}H0L${n} ${middle}Z`;
  if (cap === 'zigzag') {
    const teeth = [0, 1, 2, 3];
    const step = h / teeth.length;
    const depth = h * 0.12;
    const right = teeth.map((at) => `L${w - depth} ${top + step * at + step / 2}L${w} ${top + step * (at + 1)}`).join('');
    const left = teeth.map((at) => `L${depth} ${bottom - step * at - step / 2}L0 ${bottom - step * (at + 1)}`).join('');
    return `M0 ${top}H${w}${right}H0${left}Z`;
  }
  if (cap === 'ticket') {
    const r = h / 2;
    return `M0 ${top}H${w}A${r} ${r} 0 0 0 ${w} ${bottom}H0A${r} ${r} 0 0 0 0 ${top}Z`;
  }
  const r = (h / 2) * (Math.min(100, Math.max(0, radius)) / 100);
  return `M${r} ${top}H${w - r}A${r} ${r} 0 0 1 ${w} ${top + r}V${bottom - r}A${r} ${r} 0 0 1 ${w - r} ${bottom}H${r}A${r} ${r} 0 0 1 0 ${bottom - r}V${top + r}A${r} ${r} 0 0 1 ${r} ${top}Z`;
}

/** Its height and that of its text, which is measured with it. */
export function badgeSizes(heightPct) {
  const h = Math.round((TILE * Math.min(100, Math.max(30, heightPct))) / 100);
  return { h, fontSize: Math.round(h * 0.5) };
}

/** A badge in one piece, to be cut in `count` tiles. `textWidth`: measured by the browser. */
export function badgeSvg(style, textWidth, icons) {
  const { h, fontSize } = badgeSizes(style.heightPct);
  const top = (TILE - h) / 2;
  const iconSize = h * 0.52;
  const gap = h * 0.2;
  const drawn = style.icon.enabled && icons[style.icon.name];
  const iconCount = drawn ? (style.icon.position === 'both' ? 2 : 1) : 0;
  const content = textWidth + iconCount * (iconSize + gap);
  const count = Math.min(MOST_TILES, Math.max(2, Math.ceil((content + h * 0.8) / TILE)));
  const w = count * TILE;

  // The icons and the text, centered together.
  let x = (w - content) / 2;
  const items = [];
  const icon = (at) => `<g transform="translate(${at} ${TILE / 2 - iconSize / 2}) scale(${iconSize / 24})" ${iconPaint(style.icon.name, paint('icon-fill', style.icon.fill), style.icon.filled, 2)}>${drawn}</g>`;
  if (drawn && style.icon.position !== 'right') {
    items.push(icon(x));
    x += iconSize + gap;
  }
  items.push(`<text x="${x + textWidth / 2}" y="${TILE / 2}" text-anchor="middle" dominant-baseline="central" ${textLook(style, fontSize)} letter-spacing="${style.letterSpacing}" fill="${paint('text-fill', style.fill)}">${escapeXml(style.uppercase ? style.text.toUpperCase() : style.text)}</text>`);
  x += textWidth;
  if (drawn && style.icon.position !== 'left') items.push(icon(x + gap));

  const defs = gradientDef('bg-fill', style.bgFill) + gradientDef('text-fill', style.fill) + gradientDef('icon-fill', style.icon.fill) + (style.shadow ? shadowFilter('shadow', style.shadowStyle) : '');
  const border = style.borderWidth > 0 ? `stroke="${escapeXml(style.borderColor)}" stroke-width="${style.borderWidth}" stroke-linejoin="round"` : '';
  // Drawn inside: the cut of the tiles would trim it.
  const inset = style.borderWidth / 2;
  const body = `<path d="${badgePath(style.cap, w - inset * 2, top + inset, h - inset * 2, style.radius)}" transform="translate(${inset} 0)" fill="${paint('bg-fill', style.bgFill)}" ${border}/>`;
  return {
    count,
    svg: `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${TILE}" viewBox="0 0 ${w} ${TILE}"><defs>${defs}</defs><g${style.shadow ? ' filter="url(#shadow)"' : ''}>${body}${items.join('')}</g></svg>`,
  };
}

/** A letter by tile; the spaces take none. */
export function letterSvgs(style) {
  const defs = gradientDef('text-fill', style.fill) + gradientDef('bg-fill', style.bgFill) + (style.shadow ? shadowFilter('shadow', style.shadowStyle) : '');
  const size = Math.round((TILE * Math.min(100, Math.max(30, style.sizePct))) / 100);
  const back = style.bgEnabled ? `<rect width="${TILE}" height="${TILE}" fill="${paint('bg-fill', style.bgFill)}"/>` : '';
  const outline = style.outlineWidth > 0 ? ` stroke="${escapeXml(style.outlineColor)}" stroke-width="${style.outlineWidth}" paint-order="stroke" stroke-linejoin="round"` : '';
  return [...style.text].filter((letter) => letter.trim()).slice(0, MOST_TILES).map((letter) =>
    `<svg xmlns="http://www.w3.org/2000/svg" width="${TILE}" height="${TILE}" viewBox="0 0 ${TILE} ${TILE}"><defs>${defs}</defs>${back}<text x="${TILE / 2}" y="${TILE / 2 + TILE * 0.03}" text-anchor="middle" dominant-baseline="central" ${textLook(style, size)} fill="${paint('text-fill', style.fill)}"${outline}${style.shadow ? ' filter="url(#shadow)"' : ''}>${escapeXml(letter)}</text></svg>`);
}
