// The icon of a role: a shape and its layers (icon, text, image) in one SVG of 256×256,
// the same one for the preview and for the image sent.
export const ICON_SIZE = 256;
const CENTER = ICON_SIZE / 2;

const ENTITIES = { '<': '&lt;', '>': '&gt;', '&': '&amp;', '"': '&quot;', "'": '&apos;' };
export const escapeXml = (value) => value.replace(/[<>&"']/g, (character) => ENTITIES[character]);
const within = (value, least, most) => Math.min(most, Math.max(least, value));

/* A fill is `{mode: 'solid' | 'gradient', a, b, angle}`, its angle in degrees, 0 going from
   left to right. */
export const solid = (color) => ({ mode: 'solid', a: color, b: color, angle: 0 });
export const paint = (id, fill) => (fill.mode === 'gradient' ? `url(#${id})` : escapeXml(fill.a));

export function gradientDef(id, fill) {
  if (fill.mode !== 'gradient') return '';
  const angle = (fill.angle * Math.PI) / 180;
  const x = Math.cos(angle) / 2;
  const y = Math.sin(angle) / 2;
  return `<linearGradient id="${id}" x1="${0.5 - x}" y1="${0.5 - y}" x2="${0.5 + x}" y2="${0.5 + y}"><stop offset="0" stop-color="${escapeXml(fill.a)}"/><stop offset="1" stop-color="${escapeXml(fill.b)}"/></linearGradient>`;
}

/** A wide area, for a far or blurred shadow not to be cut. */
export const shadowFilter = (id, { color, opacity, blur, x, y }) =>
  `<filter id="${id}" x="-50%" y="-50%" width="200%" height="200%"><feDropShadow dx="${x}" dy="${y}" stdDeviation="${blur}" flood-color="${escapeXml(color)}" flood-opacity="${opacity / 100}"/></filter>`;

export const usualShape = () => ({
  type: 'circle', fill: { mode: 'gradient', a: '#5865f2', b: '#8b5cf6', angle: 45 }, stroke: '#ffffff', strokeWidth: 0, radius: 30, scale: 94, width: 100, height: 100, rotation: 0,
});

export const newId = () => Math.random().toString(36).slice(2, 8);

export const newLayer = (kind, more = {}) => ({
  id: newId(),
  kind,
  name: 'crown',
  text: 'A',
  font: 'Arial, sans-serif',
  image: '',
  fill: solid('#ffffff'),
  size: 120,
  x: 0,
  y: 0,
  rotation: 0,
  strokeWidth: 2,
  filled: false,
  shadow: false,
  shadowStyle: { color: '#000000', opacity: 45, blur: 8, x: 0, y: 8 },
  flipX: false,
  opacity: 100,
  ...more,
});

/* The shapes. */
const pointsOf = (points) => points.map(([x, y]) => `${x.toFixed(2)},${y.toFixed(2)}`).join(' ');

/** A regular polygon, or a star with an `inner` radius. */
function polygon(corners, outer, inner) {
  const total = inner ? corners * 2 : corners;
  return pointsOf(Array.from({ length: total }, (_, at) => {
    const radius = inner && at % 2 === 1 ? inner : outer;
    const angle = ((-90 + (360 / total) * at) * Math.PI) / 180;
    return [CENTER + radius * Math.cos(angle), CENTER + radius * Math.sin(angle)];
  }));
}

function scallop(radius) {
  return pointsOf(Array.from({ length: 96 }, (_, at) => {
    const angle = (at / 96) * Math.PI * 2;
    const reach = radius * (0.93 + 0.07 * Math.cos(angle * 10));
    return [CENTER + reach * Math.cos(angle), CENTER + reach * Math.sin(angle)];
  }));
}

/** A circle with `lobes` bumps, `depth` deep. */
function wavy(radius, lobes, depth) {
  return pointsOf(Array.from({ length: 160 }, (_, at) => {
    const angle = (at / 160) * Math.PI * 2;
    const reach = radius * (1 - depth + depth * Math.cos(angle * lobes));
    return [CENTER + reach * Math.sin(angle), CENTER - reach * Math.cos(angle)];
  }));
}

/** Drawn in a square of 24, then scaled. */
const PATHS = {
  crest: 'M12 2c1.8 1.4 4.3 2.2 8 2.3v6.2c0 4.6-3.3 8.2-8 11.5C7.3 18.7 4 15.1 4 10.5V4.3C7.7 4.2 10.2 3.4 12 2z',
  shieldWide: 'M12 2.5c3 2 6.5 2.8 10 2.8v7c0 4.2-4.5 7.5-10 9.7C6.5 20 2 16.5 2 12.3v-7C5.5 5.3 9 4.5 12 2.5z',
  shieldRound: 'M12 2c1.6 1.1 3.4 1.8 5.8 1.9 1.3.1 2.2 1 2.2 2.3v6.3c0 4.3-3.4 7.6-8 9.5-4.6-1.9-8-5.2-8-9.5V6.2c0-1.3.9-2.2 2.2-2.3C8.6 3.8 10.4 3.1 12 2z',
  banner: 'M4 3h16v11l-8 7-8-7z',
  triangle: 'M12 3l10 18H2z',
};

function shield(half) {
  const c = CENTER;
  const w = half * 0.92;
  return `M${c} ${c - half} L${c + w} ${c - half * 0.62} V${c + half * 0.1} C${c + w} ${c + half * 0.62} ${c + w * 0.45} ${c + half * 0.86} ${c} ${c + half} C${c - w * 0.45} ${c + half * 0.86} ${c - w} ${c + half * 0.62} ${c - w} ${c + half * 0.1} V${c - half * 0.62} Z`;
}

const POINTS = {
  hexagon: (half) => polygon(6, half),
  star: (half) => polygon(5, half, half * 0.45),
  diamond: (half) => polygon(4, half * 1.1),
  scallop,
  flower: (half) => wavy(half * 1.04, 8, 0.14),
  seal: (half) => wavy(half * 1.02, 12, 0.08),
};

export function shapeMarkup(shape, color) {
  const { type } = shape;
  const half = CENTER * (within(shape.scale, 10, 100) / 100);
  const look = `fill="${color}" stroke="${shape.strokeWidth > 0 ? escapeXml(shape.stroke) : 'none'}" stroke-width="${shape.strokeWidth}" stroke-linejoin="round"`;
  if (type === 'circle') return `<circle cx="${CENTER}" cy="${CENTER}" r="${half}" ${look}/>`;
  if (type === 'rounded') return `<rect x="${CENTER - half}" y="${CENTER - half}" width="${half * 2}" height="${half * 2}" rx="${(half * within(shape.radius, 0, 100)) / 100}" ${look}/>`;
  if (type === 'shield') return `<path d="${shield(half)}" ${look}/>`;
  if (POINTS[type]) return `<polygon points="${POINTS[type](half)}" ${look}/>`;
  if (PATHS[type]) return `<path d="${PATHS[type]}" transform="translate(${CENTER} ${CENTER}) scale(${(half / 10).toFixed(4)}) translate(-12 -12)" ${look}/>`;
  return '';
}

/** Stretched and turned around the center. */
function placeShape({ width, height, rotation }, markup) {
  if (!markup || (width === 100 && height === 100 && rotation === 0)) return markup;
  return `<g transform="translate(${CENTER} ${CENTER}) rotate(${rotation}) scale(${width / 100} ${height / 100}) translate(${-CENTER} ${-CENTER})">${markup}</g>`;
}

/* The layers. */
export const isFlat = (icon) => icon.startsWith('disco-');

/** Those named `disco-*` are flat, the others are strokes. */
export function iconPaint(name, color, isFilled, strokeWidth) {
  if (isFlat(name)) return `fill="${color}" stroke="none"`;
  return `fill="${isFilled ? color : 'none'}" stroke="${color}" stroke-width="${strokeWidth}" stroke-linecap="round" stroke-linejoin="round"`;
}

function layerBody(layer, icons, color) {
  const { size, rotation } = layer;
  const flip = layer.flipX ? -1 : 1;
  const place = `translate(${CENTER + layer.x} ${CENTER + layer.y}) rotate(${rotation})`;
  const seen = `opacity="${within(layer.opacity, 0, 100) / 100}"`;
  if (layer.kind === 'icon') {
    const drawn = icons[layer.name];
    if (!drawn) return '';
    const scale = size / 24;
    return `<g ${seen} transform="${place} scale(${scale * flip} ${scale}) translate(-12 -12)" ${iconPaint(layer.name, color, layer.filled, layer.strokeWidth)}>${drawn}</g>`;
  }
  if (layer.kind === 'text') {
    return `<text ${seen} transform="${place} scale(${flip} 1)" text-anchor="middle" dominant-baseline="central" font-family="${escapeXml(layer.font)}" font-weight="700" font-size="${size}" fill="${color}">${escapeXml(layer.text)}</text>`;
  }
  if (!layer.image.startsWith('data:image/')) return '';
  return `<image ${seen} href="${escapeXml(layer.image)}" x="${-size / 2}" y="${-size / 2}" width="${size}" height="${size}" preserveAspectRatio="xMidYMid meet" transform="${place} scale(${flip} 1)"/>`;
}

export function roleIconSvg(shape, layers, icons) {
  const parts = layers.map((layer) => {
    const color = `g-${layer.id}`;
    const shadow = `s-${layer.id}`;
    const body = layerBody(layer, icons, paint(color, layer.fill));
    return {
      defs: gradientDef(color, layer.fill) + (layer.shadow ? shadowFilter(shadow, layer.shadowStyle) : ''),
      // Around the layer: the shadow follows neither its size nor its angle.
      body: layer.shadow && body ? `<g filter="url(#${shadow})">${body}</g>` : body,
    };
  });
  const defs = gradientDef('shape-fill', shape.fill) + parts.map((part) => part.defs).join('');
  const drawn = placeShape(shape, shapeMarkup(shape, paint('shape-fill', shape.fill)));
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${ICON_SIZE}" height="${ICON_SIZE}" viewBox="0 0 ${ICON_SIZE} ${ICON_SIZE}"><defs>${defs}</defs>${drawn}${parts.map((part) => part.body).join('')}</svg>`;
}
