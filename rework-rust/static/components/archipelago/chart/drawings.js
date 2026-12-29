// What lives on the map, each on its canvas.
import { boat } from './boat.js';
import { corsairs, giantCrab, iceGiant, lavaSerpent } from './prowlers.js';
import { kraken, whiteWhale } from './sea_creatures.js';

// What a drawing takes around its point, in its own units: `chart.css` puts that point in place.
const DRAWINGS = {
  boat: { left: -46, top: -66, width: 94, height: 82 },
  kraken: { left: -63, top: -54, width: 126, height: 78, paint: kraken },
  whale: { left: -62, top: -52, width: 112, height: 68, paint: whiteWhale },
  corsair: { left: -34, top: -58, width: 68, height: 72, paint: corsairs },
  lava_serpent: { left: -48, top: -58, width: 100, height: 74, paint: lavaSerpent },
  ice_giant: { left: -54, top: -56, width: 110, height: 72, paint: iceGiant },
  giant_crab: { left: -42, top: -50, width: 84, height: 62, paint: giantCrab },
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
  const paint = frame.paint ?? boat(JSON.parse(colors), { pet, decor: JSON.parse(decor) });
  paint(ctx);
}
