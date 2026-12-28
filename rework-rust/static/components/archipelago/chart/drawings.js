// What lives on the map, each on its canvas.
import { boat } from './boat.js';
import { kraken, whiteWhale } from './sea_creatures.js';

// What a drawing takes around its point, in its own units: `chart.css` puts that point in place.
const DRAWINGS = {
  boat: { left: -46, top: -66, width: 94, height: 82 },
  kraken: { left: -63, top: -54, width: 126, height: 78 },
  whale: { left: -62, top: -52, width: 112, height: 68 },
};
/** Pixels per unit: sharp even fully enlarged. */
const DENSITY = 4;

export function draw(canvas) {
  const { drawing, colors, pet, decor } = canvas.dataset;
  const frame = DRAWINGS[drawing];
  canvas.width = frame.width * DENSITY;
  canvas.height = frame.height * DENSITY;
  const ctx = canvas.getContext('2d');
  ctx.scale(DENSITY, DENSITY);
  ctx.translate(-frame.left, -frame.top);
  if (drawing === 'boat') boat(JSON.parse(colors), { pet, decor: JSON.parse(decor) })(ctx);
  else (drawing === 'kraken' ? kraken : whiteWhale)(ctx);
}
