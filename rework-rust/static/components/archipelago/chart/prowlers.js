// What roams the sea: the corsairs, and the monster of its mood (`archipelago/sprites.ts`
// of the bot).
import { crab } from './boat.js';
import { AMBER, CORAL, CREAM, box, oval, polygon, stroke } from './brushes.js';

const SHADOW = 'rgba(10, 80, 110, 0.3)';
const FOAM = 'rgba(255, 255, 255, 0.85)';
const SAILS = '#39414f';

const sail = (ctx, left, top, width, height) => {
  ctx.fillStyle = SAILS;
  ctx.beginPath();
  ctx.moveTo(left, top);
  ctx.lineTo(left + width, top);
  ctx.quadraticCurveTo(left + width + 5, top + height / 2, left + width, top + height);
  ctx.lineTo(left, top + height);
  ctx.quadraticCurveTo(left + 5, top + height / 2, left, top);
  ctx.fill();
};

export const corsairs = (ctx) => {
  oval(ctx, 0, 8, 32, 6, 'rgba(10, 80, 110, 0.32)');
  ctx.fillStyle = '#4d3a35';
  ctx.beginPath();
  ctx.moveTo(-28, -14);
  ctx.lineTo(-14, -8);
  ctx.lineTo(16, -8);
  ctx.lineTo(28, -15);
  ctx.quadraticCurveTo(24, 9, 12, 9);
  ctx.lineTo(-14, 9);
  ctx.quadraticCurveTo(-25, 8, -28, -14);
  ctx.fill();
  polygon(ctx, [[-28, -14], [-14, -8], [16, -8], [28, -15], [27, -10], [16, -4], [-14, -4], [-27, -10]], '#6d5148');
  for (const x of [-12, -1, 10]) {
    box(ctx, x, -1, 6, 5, 1, '#2b211f');
    oval(ctx, x + 3, 1.5, 1.7, 1.7, '#8693a0');
  }
  box(ctx, -11, -48, 2.2, 40, 1, '#3a2a26');
  box(ctx, 9, -42, 2.2, 34, 1, '#3a2a26');
  sail(ctx, -21, -45, 21, 28);
  sail(ctx, 2, -39, 17, 23);
  // The skull of the main sail.
  oval(ctx, -8, -33, 5, 4.6, CREAM);
  box(ctx, -10.6, -31, 5.2, 4.4, 1, CREAM);
  oval(ctx, -9.9, -33, 1.3, 1.5, SAILS);
  oval(ctx, -6.1, -33, 1.3, 1.5, SAILS);
  stroke(ctx, CREAM, 1.5, () => {
    ctx.moveTo(-14, -25);
    ctx.lineTo(-2, -20.5);
    ctx.moveTo(-2, -25);
    ctx.lineTo(-14, -20.5);
  });
  polygon(ctx, [[-10, -48], [4, -51.5], [-10, -55]], CORAL[1]);
};

/** Three rings of lava out of the water, a horned head and embers. */
export const lavaSerpent = (ctx) => {
  oval(ctx, 0, 6, 46, 9, SHADOW);
  const scales = (trace) => {
    stroke(ctx, '#b3361f', 9, trace);
    stroke(ctx, '#f2703a', 4, trace);
  };
  for (const [x, width, height] of [[-30, 8, 18], [-8, 9, 24]]) {
    scales(() => {
      ctx.moveTo(x - width, 6);
      ctx.bezierCurveTo(x - width, -height, x + width, -height, x + width, 6);
    });
  }
  scales(() => {
    ctx.moveTo(14, 6);
    ctx.bezierCurveTo(14, -30, 30, -40, 30, -36);
  });
  oval(ctx, 32, -38, 10, 7, '#c9432a');
  polygon(ctx, [[26, -43], [22, -54], [31, -45]], AMBER[0]);
  polygon(ctx, [[34, -44], [37, -55], [39, -43]], AMBER[0]);
  oval(ctx, 35, -40, 2.2, 2.2, '#ffe07a');
  oval(ctx, 35.4, -40, 1, 1.4, '#2b1a14');
  stroke(ctx, '#2b1a14', 1.4, () => {
    ctx.moveTo(36, -35);
    ctx.lineTo(42, -35);
  });
  for (const [x, y, radius] of [[-38, -4, 2], [4, -32, 1.6], [46, -50, 1.8], [-18, -28, 1.4]]) oval(ctx, x, y, radius, radius, '#ffb347');
  for (const [x, rx] of [[-30, 11], [-8, 12], [14, 8]]) oval(ctx, x, 7, rx, 3.5, FOAM);
};

/** An iceberg that opened its eyes, arms raised. */
export const iceGiant = (ctx) => {
  oval(ctx, 0, 6, 44, 9, SHADOW);
  polygon(ctx, [[-36, -6], [-50, -18], [-46, -2]], '#cfeaf7');
  polygon(ctx, [[37, -8], [52, -22], [48, -4]], '#a9d4ea');
  polygon(ctx, [[-38, 6], [-30, -22], [-14, -44], [4, -52], [22, -38], [34, -16], [40, 6]], '#e8f6fd');
  polygon(ctx, [[4, -52], [22, -38], [34, -16], [40, 6], [12, 6], [8, -30]], '#bfe1f2');
  polygon(ctx, [[-14, -44], [4, -52], [-2, -40]], '#ffffff');
  for (const side of [-1, 1]) {
    oval(ctx, side * 10, -24, 4.6, 5, '#2b5c7a');
    oval(ctx, side * 10 + 1.2, -25.4, 1.4, 1.4, '#ffffff');
    polygon(ctx, [[side * 17, -33], [side * 3, -29], [side * 3, -31], [side * 16, -36]], '#8fc2dd');
  }
  stroke(ctx, '#2b5c7a', 2, () => {
    ctx.moveTo(-7, -11);
    ctx.lineTo(0, -14);
    ctx.lineTo(7, -11);
  });
  for (const [x, rx] of [[-30, 12], [0, 18], [32, 11]]) oval(ctx, x, 7, rx, 3.5, FOAM);
};

/** The companion on board, giant, its claws out of the water. */
export const giantCrab = (ctx) => {
  oval(ctx, 0, 3, 40, 8, SHADOW);
  ctx.save();
  ctx.scale(7, 7);
  crab(ctx);
  ctx.restore();
  for (const [x, rx] of [[-26, 10], [0, 14], [26, 10]]) oval(ctx, x, 4, rx, 3, FOAM);
};
