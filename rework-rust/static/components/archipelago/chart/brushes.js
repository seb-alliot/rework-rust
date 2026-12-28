// The colors and the shapes the drawings of the sea are made of. Each drawing stands on
// the ground at (0, 0) and goes up in the negative y; the light comes from the left.
// A color in the sun, then in the shade.
export const CORAL = ['#f2705d', '#d4533f'];
export const AMBER = ['#ffc857', '#e0a53a'];
export const AZURE = ['#5f9fe0', '#447fbd'];
export const VIOLET = ['#a98be0', '#8a6bc4'];
export const MINT = ['#5cc9a7', '#3fa587'];
export const CREAM = '#fffaf0';

export function polygon(ctx, points, color) {
  ctx.fillStyle = color;
  ctx.beginPath();
  for (const [x, y] of points) ctx.lineTo(x, y);
  ctx.closePath();
  ctx.fill();
}

export function oval(ctx, x, y, rx, ry, color) {
  ctx.fillStyle = color;
  ctx.beginPath();
  ctx.ellipse(x, y, rx, ry, 0, 0, Math.PI * 2);
  ctx.fill();
}

export function box(ctx, x, y, w, h, radius, color) {
  ctx.fillStyle = color;
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, radius);
  ctx.fill();
}

export function stroke(ctx, color, width, trace) {
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  ctx.lineCap = 'round';
  ctx.beginPath();
  trace();
  ctx.stroke();
}
