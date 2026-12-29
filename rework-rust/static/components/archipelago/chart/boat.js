// A boat, with what its crew put on it (`archipelago/sprites.ts` of the bot).
import { AMBER, AZURE, CORAL, CREAM, MINT, VIOLET, box, oval, polygon, stroke } from './brushes.js';

/** The companions on board. */
export const crab = (ctx) => {
  stroke(ctx, CORAL[1], 0.8, () => {
    for (const side of [-1, 1]) for (const reach of [3.4, 4.6]) {
      ctx.moveTo(side * 2, -1.6);
      ctx.lineTo(side * reach, 0);
    }
    for (const side of [-1, 1]) {
      ctx.moveTo(side * 2.6, -2.6);
      ctx.lineTo(side * 4.6, -4.6);
    }
  });
  for (const side of [-1, 1]) oval(ctx, side * 4.8, -5.6, 1.5, 1.3, CORAL[0]);
  oval(ctx, 0, -2.4, 3.6, 2.3, CORAL[0]);
  for (const x of [-1.2, 1.2]) {
    oval(ctx, x, -4.6, 0.95, 1.05, CREAM);
    oval(ctx, x + 0.2, -4.5, 0.45, 0.55, '#2b2140');
  }
};
const parrot = (ctx) => {
  polygon(ctx, [[-1.6, -2], [-4.4, 4.6], [-2, 4], [0.4, -0.6]], AZURE[1]);
  oval(ctx, 0, -3, 2.6, 3.7, MINT[0]);
  oval(ctx, -1.1, -2.6, 1.7, 2.9, MINT[1]);
  oval(ctx, 0.7, -7, 2.4, 2.3, CORAL[0]);
  oval(ctx, 1.4, -7.1, 1, 1, CREAM);
  oval(ctx, 1.6, -7.1, 0.45, 0.5, '#2b2140');
  polygon(ctx, [[2.6, -8], [5, -6.6], [3, -5.2]], AMBER[0]);
};
const cat = (ctx) => {
  stroke(ctx, AMBER[1], 1.2, () => {
    ctx.moveTo(-2.4, -0.8);
    ctx.quadraticCurveTo(-6, -1, -5, -5.4);
  });
  oval(ctx, 0, -2.9, 2.9, 3.2, AMBER[0]);
  oval(ctx, 0.7, -2.2, 1.5, 2, CREAM);
  polygon(ctx, [[-2.2, -8], [-2, -11.2], [0.2, -9.2]], AMBER[1]);
  polygon(ctx, [[3, -8], [2.8, -11.2], [0.6, -9.2]], AMBER[1]);
  oval(ctx, 0.4, -7.3, 2.9, 2.5, AMBER[0]);
  for (const x of [-0.7, 1.6]) oval(ctx, x, -7.5, 0.45, 0.65, '#2b2140');
  oval(ctx, 0.5, -6.4, 0.5, 0.35, CORAL[0]);
};

function seatPet(ctx, { pet, hold = 0, pantry = 0 }) {
  if (!pet) return;
  const seats = {
    PARROT: { sprite: parrot, x: 0, y: -43 },
    CRAB: { sprite: crab, x: 19, y: hold > 2 ? -11 : -6 },
    CAT: { sprite: cat, x: -16.5, y: pantry > 2 ? -11 : -5 },
  };
  const { sprite, x, y } = seats[pet];
  ctx.save();
  ctx.translate(x, y);
  sprite(ctx);
  ctx.restore();
}

function star(ctx, x, y, radius, color) {
  polygon(ctx, Array.from({ length: 10 }, (_, index) => {
    const angle = (Math.PI / 5) * index - Math.PI / 2;
    const reach = index % 2 ? radius * 0.45 : radius;
    return [x + Math.cos(angle) * reach, y + Math.sin(angle) * reach];
  }), color);
}
const MAST_TOP = -46;
const flag = (color, emblem) => (ctx) => {
  box(ctx, -0.9, MAST_TOP - 17, 1.8, 18, 0.8, '#7a4a2b');
  oval(ctx, 0, MAST_TOP - 17.5, 1.5, 1.5, AMBER[0]);
  polygon(ctx, [[-1, MAST_TOP - 16], [-19, MAST_TOP - 14.5], [-15.5, MAST_TOP - 10], [-19, MAST_TOP - 5.5], [-1, MAST_TOP - 5]], color);
  emblem(ctx);
};
const lantern = (light, halo) => (ctx) => {
  const glow = ctx.createRadialGradient(-23, -13, 0, -23, -13, 13);
  glow.addColorStop(0, halo);
  glow.addColorStop(1, 'rgba(255, 255, 255, 0)');
  polygon(ctx, [[-36, -26], [-10, -26], [-10, 0], [-36, 0]], glow);
  stroke(ctx, '#7a4a2b', 1.6, () => {
    ctx.moveTo(-18.5, -5);
    ctx.quadraticCurveTo(-18.5, -20, -23, -19);
  });
  box(ctx, -25.6, -18, 5.2, 1.8, 0.8, '#46536b');
  box(ctx, -25, -16.4, 4, 6, 1.2, light);
  box(ctx, -25.6, -10.8, 5.2, 1.6, 0.8, '#46536b');
};

function carving(ctx, [light, shade]) {
  polygon(ctx, [[16, -3], [21, -7], [25, -15], [29, -15], [27, -6], [20, 1]], shade);
  polygon(ctx, [[18, -5], [21.5, -8], [25, -15], [27, -15], [25, -7]], light);
}
const DECOR_SPRITES = {
  DOLPHIN: (ctx) => {
    polygon(ctx, [[23, -16], [19, -21.5], [28, -18]], AZURE[1]);
    ctx.fillStyle = AZURE[0];
    ctx.beginPath();
    ctx.moveTo(16, -1);
    ctx.bezierCurveTo(16, -16, 26, -21, 32, -16);
    ctx.quadraticCurveTo(34, -14.5, 39.5, -14);
    ctx.quadraticCurveTo(40.5, -12.6, 38.5, -12);
    ctx.quadraticCurveTo(33, -11, 30, -9.5);
    ctx.bezierCurveTo(26, -6, 24, 1, 18, 2);
    ctx.fill();
    ctx.fillStyle = CREAM;
    ctx.beginPath();
    ctx.moveTo(38, -12.2);
    ctx.quadraticCurveTo(32, -12.6, 28.5, -11);
    ctx.quadraticCurveTo(23.5, -7, 20, 1.2);
    ctx.quadraticCurveTo(25, -1, 30, -9.5);
    ctx.fill();
    polygon(ctx, [[23, -8], [19, -1.5], [26, -6]], AZURE[1]);
    oval(ctx, 31.4, -14.8, 1, 1.1, '#2b2140');
  },
  UNICORN: (ctx) => {
    carving(ctx, [CREAM, '#e6dcc9']);
    polygon(ctx, [[23, -17], [29, -18], [35, -12], [33, -10], [26, -12]], CREAM);
    polygon(ctx, [[28, -17], [36, -26], [30.5, -16]], AMBER[0]);
    for (const [x, y] of [[22, -15], [20.5, -11], [18.8, -7.5]]) oval(ctx, x, y, 2.4, 2.6, VIOLET[0]);
    oval(ctx, 29, -14.8, 0.9, 0.9, '#2b2140');
  },
  DRAGON: (ctx) => {
    carving(ctx, MINT);
    polygon(ctx, [[23, -18], [30, -20], [38, -15], [37, -12.5], [30, -12], [25, -11]], MINT[0]);
    polygon(ctx, [[30, -12], [37, -11], [30, -9.4], [26, -10]], MINT[1]);
    for (const [x, y] of [[22, -17], [20, -12.5], [18, -8]]) polygon(ctx, [[x + 2, y - 2], [x - 3.5, y - 1], [x + 1, y + 3]], CORAL[0]);
    polygon(ctx, [[25, -18], [21, -25], [29, -19]], AMBER[0]);
    oval(ctx, 30, -16.4, 1.1, 1.1, AMBER[0]);
    polygon(ctx, [[38, -13], [45, -15], [42, -12], [46, -10], [38, -11]], '#ff8a4c');
  },
  PENNANT: flag(CREAM, (ctx) => {
    for (const x of [-6, -13]) polygon(ctx, [[x, MAST_TOP - 15.6], [x - 3.5, MAST_TOP - 15.3], [x - 3.5, MAST_TOP - 5.3], [x, MAST_TOP - 5.2]], CORAL[0]);
  }),
  STAR: flag(AZURE[1], (ctx) => star(ctx, -8.5, MAST_TOP - 10.2, 4.2, AMBER[0])),
  SKULL: flag('#39414f', (ctx) => {
    oval(ctx, -8.5, MAST_TOP - 11, 3.3, 3, CREAM);
    box(ctx, -10.2, MAST_TOP - 9.6, 3.4, 2.8, 0.6, CREAM);
    for (const x of [-9.7, -7.3]) oval(ctx, x, MAST_TOP - 11, 0.8, 0.9, '#39414f');
  }),
  GOLD: lantern('#ffe07a', 'rgba(255, 224, 122, 0.85)'),
  EMERALD: lantern('#7df0b4', 'rgba(110, 240, 175, 0.85)'),
  AMETHYST: lantern('#d6b3ff', 'rgba(200, 150, 255, 0.9)'),
  BUBBLES: (ctx) => {
    for (const [x, y, radius] of [[-23, 6, 3], [-29, 3, 2.2], [-31, 9, 3.4], [-37, 5, 2.4], [-41, 10, 1.8]]) {
      oval(ctx, x, y, radius, radius, 'rgba(255, 255, 255, 0.6)');
      oval(ctx, x - radius * 0.3, y - radius * 0.35, radius * 0.35, radius * 0.35, '#ffffff');
    }
  },
  STARDUST: (ctx) => {
    for (const [x, y, radius] of [[-24, 5, 3.4], [-31, 9, 4], [-35, 2, 2.6], [-41, 8, 3]]) star(ctx, x, y, radius, radius > 3.2 ? AMBER[0] : '#fff3c4');
  },
  RAINBOW: (ctx) => {
    [CORAL[0], AMBER[0], MINT[0], AZURE[0], VIOLET[0]].forEach((color, index) => stroke(ctx, color, 2.3, () => {
      const y = 0.5 + index * 2.1;
      ctx.moveTo(-17, y);
      ctx.bezierCurveTo(-25, y - 4, -33, y + 5, -43, y + 1);
    }));
  },
};
export const boat = ([sail, sailShade], gear) => (ctx) => {
  const adorn = (slot) => {
    const decor = gear?.decor?.[slot];
    if (decor) DECOR_SPRITES[decor](ctx);
    return decor !== undefined;
  };
  if (!adorn('wake')) {
    stroke(ctx, 'rgba(255, 255, 255, 0.65)', 2, () => {
      ctx.moveTo(-20, 5);
      ctx.lineTo(-34, 8);
      ctx.moveTo(-18, 9);
      ctx.lineTo(-27, 12);
    });
  }
  oval(ctx, 0, 6, 22, 5, 'rgba(10, 80, 110, 0.28)');
  for (let index = 0; index < (gear?.hold ?? 0); index++) box(ctx, 2.6 + index * 5.6, -11, 5.3, 6, 0.8, index % 2 ? '#c98f4e' : '#dba65f');
  for (let index = 0; index < (gear?.pantry ?? 0); index++) box(ctx, -7 - index * 4.6, -11, 4, 6, 1.6, index % 2 ? '#7a4a2b' : '#94603a');
  ctx.fillStyle = '#a8693a';
  ctx.beginPath();
  ctx.moveTo(-20, -5);
  ctx.lineTo(22, -6);
  ctx.quadraticCurveTo(16, 7, 8, 7);
  ctx.lineTo(-10, 7);
  ctx.quadraticCurveTo(-18, 6, -20, -5);
  ctx.fill();
  for (let index = 0; index < (gear?.hull ?? 0); index++) polygon(ctx, [[-12 + index * 9, -2], [-9 + index * 9, -2], [-9 + index * 9, 7], [-12 + index * 9, 6]], '#5d6b7a');
  polygon(ctx, [[-20, -5], [22, -6], [20, -2.5], [-19, -1.5]], CREAM);
  adorn('figurehead');
  adorn('lantern');
  adorn('flag');
  box(ctx, -1.2, -46, 2.6, 41, 1, '#7a4a2b');
  const canvas = (color, left, top, bulge) => {
    ctx.fillStyle = color;
    ctx.beginPath();
    ctx.moveTo(left, top);
    ctx.quadraticCurveTo(bulge[0], bulge[1], left < 0 ? -15 : 19, -10);
    ctx.lineTo(left, -10);
    ctx.fill();
  };
  canvas(sail, 3, -43, [24, -24]);
  canvas(sailShade, 11, -34, [22, -22]);
  canvas(CREAM, -3, -37, [-16, -22]);
  if (gear) seatPet(ctx, gear);
};
