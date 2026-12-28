// The kraken and the white whale (`archipelago/sprites.ts` of the bot).
import { CREAM, VIOLET, oval, polygon, stroke } from './brushes.js';

export const kraken = (ctx) => {
  oval(ctx, 0, 6, 62, 17, 'rgba(10, 80, 110, 0.32)');
  const arm = (side, base, bend, top, tip, width) => {
    const trace = () => {
      ctx.moveTo(side * base, 6);
      ctx.bezierCurveTo(side * (base + bend), -8, side * (base + bend), top, side * tip, top);
    };
    stroke(ctx, VIOLET[1], width, trace);
    stroke(ctx, VIOLET[0], width * 0.45, trace);
    for (const [step, y] of [[0.62, -6], [0.78, -17]]) oval(ctx, side * (base + bend * step), y, 2, 2, '#e9dcfb');
  };
  arm(-1, 40, 16, -40, 40, 9);
  arm(1, 40, 16, -46, 42, 9);
  arm(-1, 25, 12, -20, 24, 8);
  arm(1, 25, 12, -24, 25, 8);

  ctx.fillStyle = VIOLET[1];
  ctx.beginPath();
  ctx.moveTo(-21, 8);
  ctx.bezierCurveTo(-34, -56, 34, -56, 21, 8);
  ctx.fill();
  ctx.save();
  ctx.clip();
  oval(ctx, -7, -20, 23, 29, VIOLET[0]);
  for (const [x, y, r] of [[-12, -35, 3.4], [-3, -40, 2.2], [-16, -27, 2]]) oval(ctx, x, y, r, r * 0.85, '#c9b4f0');
  ctx.restore();
  for (const x of [-8, 8]) {
    oval(ctx, x, -15, 5.6, 6.2, CREAM);
    oval(ctx, x * 0.8, -13.6, 2.6, 3.4, '#2b2140');
    polygon(ctx, [[x - 7, x < 0 ? -23 : -17], [x + 7, x < 0 ? -17 : -23], [x + 7, -26], [x - 7, -26]], VIOLET[0]);
  }
  stroke(ctx, '#2b2140', 2, () => {
    ctx.moveTo(-5, -2);
    ctx.quadraticCurveTo(0, -6, 5, -2);
  });
  // The foam hides the bottom of the body.
  for (const [x, y, rx] of [[-40, 7, 11], [40, 7, 11], [-23, 9, 12], [23, 9, 12], [0, 10, 21]]) oval(ctx, x, y, rx, 4, 'rgba(255, 255, 255, 0.85)');
};
export const whiteWhale = (ctx) => {
  const [light, shade] = ['#ffffff', '#d3e4f0'];
  oval(ctx, 0, 5, 44, 8, 'rgba(10, 80, 110, 0.28)');
  ctx.fillStyle = shade;
  ctx.beginPath();
  ctx.moveTo(-30, 0);
  ctx.quadraticCurveTo(-46, -6, -44, -24);
  ctx.lineTo(-37, -24);
  ctx.quadraticCurveTo(-36, -12, -20, -12);
  ctx.fill();
  ctx.fillStyle = '#f4fafd';
  ctx.beginPath();
  ctx.moveTo(-40, -22);
  ctx.quadraticCurveTo(-58, -24, -60, -38);
  ctx.quadraticCurveTo(-46, -38, -40, -29);
  ctx.quadraticCurveTo(-36, -38, -23, -40);
  ctx.quadraticCurveTo(-24, -25, -40, -22);
  ctx.fill();
  const traceBody = () => {
    ctx.beginPath();
    ctx.moveTo(-36, -2);
    ctx.bezierCurveTo(-26, -30, 22, -42, 38, -12);
    ctx.quadraticCurveTo(43, 4, 28, 5);
    ctx.lineTo(-24, 5);
    ctx.quadraticCurveTo(-34, 4, -36, -2);
  };
  ctx.fillStyle = light;
  traceBody();
  ctx.fill();
  ctx.save();
  traceBody();
  ctx.clip();
  oval(ctx, 8, 9, 46, 13, shade);
  for (const y of [-1, 2.4]) {
    stroke(ctx, '#b4cfe0', 1.1, () => {
      ctx.moveTo(8, y);
      ctx.quadraticCurveTo(22, y + 1, 38, y - 5);
    });
  }
  ctx.restore();
  polygon(ctx, [[4, -3], [-10, 8], [1, 7], [13, -2]], '#e2eef6');
  stroke(ctx, '#5b8296', 1.5, () => {
    ctx.moveTo(29, -5);
    ctx.quadraticCurveTo(34, -4, 38, -8);
  });
  oval(ctx, 25, -12, 2.1, 2.4, '#17303f');
  oval(ctx, 25.8, -12.9, 0.7, 0.7, '#ffffff');
  oval(ctx, 21, -7, 2.6, 1.6, 'rgba(242, 112, 93, 0.35)');
  stroke(ctx, '#8fd8ea', 2.6, () => {
    ctx.moveTo(10, -32);
    ctx.quadraticCurveTo(10, -46, 1, -47);
    ctx.moveTo(10, -32);
    ctx.quadraticCurveTo(10, -48, 20, -48);
  });
  stroke(ctx, 'rgba(255, 255, 255, 0.9)', 2.2, () => {
    ctx.moveTo(-46, 5);
    ctx.quadraticCurveTo(-41, 0, -36, 5);
    ctx.moveTo(34, 6);
    ctx.quadraticCurveTo(40, 1, 47, 6);
  });
};
