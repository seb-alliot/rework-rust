// `components/archipelago/chart.html`: the map of the sea, which is moved and enlarged,
// and what lives on it, drawn here (`archipelago/sprites.ts` of the bot).
import { visitSignal } from 'kotbo/page';
import { applyComputedStyles } from 'kotbo/styles';

// --- The drawings. Each stands on the ground at (0, 0) and goes up in the negative y;
// the light comes from the left. ---
// A color in the sun, then in the shade.
const CORAL = ['#f2705d', '#d4533f'];
const AMBER = ['#ffc857', '#e0a53a'];
const AZURE = ['#5f9fe0', '#447fbd'];
const VIOLET = ['#a98be0', '#8a6bc4'];
const MINT = ['#5cc9a7', '#3fa587'];
const CREAM = '#fffaf0';

function polygon(ctx, points, color) {
  ctx.fillStyle = color;
  ctx.beginPath();
  for (const [x, y] of points) ctx.lineTo(x, y);
  ctx.closePath();
  ctx.fill();
}

function oval(ctx, x, y, rx, ry, color) {
  ctx.fillStyle = color;
  ctx.beginPath();
  ctx.ellipse(x, y, rx, ry, 0, 0, Math.PI * 2);
  ctx.fill();
}

function box(ctx, x, y, w, h, radius, color) {
  ctx.fillStyle = color;
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, radius);
  ctx.fill();
}

function stroke(ctx, color, width, trace) {
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  ctx.lineCap = 'round';
  ctx.beginPath();
  trace();
  ctx.stroke();
}
/** The companions on board. */
const crab = (ctx) => {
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
const boat = ([sail, sailShade], gear) => (ctx) => {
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
const kraken = (ctx) => {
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
const whiteWhale = (ctx) => {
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

// What a drawing takes around its point, in its own units: `chart.css` puts that point in place.
const DRAWINGS = {
  boat: { left: -46, top: -66, width: 94, height: 82 },
  kraken: { left: -63, top: -54, width: 126, height: 78 },
  whale: { left: -62, top: -52, width: 112, height: 68 },
};
/** Pixels per unit: sharp even fully enlarged. */
const DENSITY = 4;

function draw(canvas) {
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

// --- The framing: an image that fills its frame, enlarged then moved without ever leaving
// it. All is in fractions of the frame, right whatever the size of the window. ---
const ZOOM_MIN = 1;
const ZOOM_MAX = 5;
const ZOOM_STEP = 1.5;
/** Part of the frame an arrow goes through. */
const KEY_STEP = 0.1;
const CENTER = { x: 0.5, y: 0.5 };
/** Under it, the whole map is as fine as a detail. */
const DETAIL_FROM = 2;
/** The detail goes past the view: a small move asks for no other. */
const DETAIL_OVERSCAN = 1.3;
/** Enlarged past it, a detail is blurred again. */
const DETAIL_STRETCH = 1.3;
/** The map follows the players as long as the page is looked at. */
const REFRESH_MS = 20_000;
/** The detail waits for the gesture to settle. */
const DETAIL_DELAY_MS = 300;

const clamp = (value, min, max) => Math.min(max, Math.max(min, value));

/** Moves the map; its edges stop at those of the frame. */
const pan = ({ zoom, x, y }, dx, dy) => ({ zoom, x: clamp(x + dx, 1 - zoom, 0), y: clamp(y + dy, 1 - zoom, 0) });

/** Enlarges around a point of the frame, which stays under the pointer. */
function zoomAt(view, factor, point) {
  const zoom = clamp(view.zoom * factor, ZOOM_MIN, ZOOM_MAX);
  const ratio = zoom / view.zoom;
  return pan({ zoom, x: point.x - (point.x - view.x) * ratio, y: point.y - (point.y - view.y) * ratio }, 0, 0);
}

/** The part of the map to draw finely for this view, or `null` when the ground is enough. */
function detailArea(view) {
  if (view.zoom < DETAIL_FROM) return null;
  const zoom = Math.max(ZOOM_MIN, view.zoom / DETAIL_OVERSCAN);
  const start = (offset) => clamp((0.5 - offset) / view.zoom - 0.5 / zoom, 0, 1 - 1 / zoom);
  return { x: start(view.x), y: start(view.y), zoom };
}

/** Is this detail still enough for the view? */
function coversView(area, view) {
  if (view.zoom > area.zoom * DETAIL_OVERSCAN * DETAIL_STRETCH) return false;
  const holds = (start, offset) => -offset / view.zoom >= start - 1e-6 && (1 - offset) / view.zoom <= start + 1 / area.zoom + 1e-6;
  return holds(area.x, view.x) && holds(area.y, view.y);
}

// --- The map of the page. ---
// Kept when the fog is lifted or put back: the map is then drawn again by the server.
let view = { zoom: ZOOM_MIN, x: 0, y: 0 };

// One the page kept while what is around it was drawn again goes on as it was.
const started = new WeakSet();

function start(chart) {
  const frame = chart.querySelector('[data-frame]');
  if (!frame || started.has(chart)) return;
  started.add(chart);
  const sheet = frame.querySelector('[data-sheet]');
  const ground = frame.querySelector('[data-ground]');
  const failure = chart.querySelector('[data-failure]');
  const [out, closer] = ['out', 'in'].map((way) => chart.querySelector(`[data-zoom="${way}"]`));
  const withQuery = (key, value) => {
    const address = new URL(chart.dataset.image, location.href);
    address.searchParams.set(key, value);
    return address.href;
  };
  let detail = null;
  let waiting = 0;
  let shownRevision = '';
  let asking = false;

  /** Loads an image before it is shown; `null` when it can't be. */
  async function load(address) {
    const image = new Image();
    image.src = address;
    try {
      await image.decode();
      return image;
    } catch {
      return null;
    }
  }

  function dropDetail() {
    detail?.image.remove();
    detail = null;
  }

  function askDetail() {
    clearTimeout(waiting);
    const area = shownRevision ? detailArea(view) : null;
    if (!area || (detail && coversView(detail.area, view))) return;
    const asked = setTimeout(async () => {
      const image = await load(withQuery('area', [area.x, area.y, area.zoom].join(',')));
      if (!image || waiting !== asked || !chart.isConnected) return;
      dropDetail();
      image.alt = '';
      image.draggable = false;
      image.className = 'archipelago-chart__detail';
      image.dataset.style = `--x: ${area.x}; --y: ${area.y}; --zoom: ${area.zoom}`;
      ground.after(image);
      applyComputedStyles(sheet);
      detail = { image, area };
    }, DETAIL_DELAY_MS);
    waiting = asked;
  }

  function show(next) {
    view = next;
    for (const [name, value] of Object.entries(view)) sheet.style.setProperty(`--${name}`, value);
    const isWhole = view.zoom <= ZOOM_MIN;
    frame.classList.toggle('is-enlarged', !isWhole);
    out.disabled = !shownRevision || isWhole;
    closer.disabled = !shownRevision || view.zoom >= ZOOM_MAX;
    askDetail();
  }

  /** The boats move often; the ground, heavier, is asked for again only once it changed. */
  async function showGround() {
    const life = sheet.querySelector('[data-revision]');
    const { revision } = life.dataset;
    if (revision === shownRevision || asking) return;
    asking = true;
    const image = await load(withQuery('revision', revision));
    asking = false;
    if (!chart.isConnected) return;
    // Without a new ground, the former one stays, and is asked for again at the next turn.
    if (!image) {
      if (!shownRevision) {
        failure.hidden = false;
        frame.hidden = true;
      }
      return;
    }
    ground.src = image.src;
    ground.hidden = false;
    shownRevision = revision;
    frame.removeAttribute('aria-busy');
    dropDetail();
    show(view);
  }

  const drawLife = () => sheet.querySelectorAll('canvas[data-drawing]').forEach(draw);

  const pointOf = (event) => {
    const box = frame.getBoundingClientRect();
    return { x: (event.clientX - box.left) / box.width, y: (event.clientY - box.top) / box.height };
  };

  // At the end of its course, the wheel is the page's again.
  frame.addEventListener('wheel', (event) => {
    if (!shownRevision) return;
    const next = zoomAt(view, Math.exp(-event.deltaY * 0.002), pointOf(event));
    if (next.zoom === view.zoom) return;
    event.preventDefault();
    show(next);
  }, { passive: false });

  // A finger or the mouse moves it, two fingers enlarge it. No drag and drop: a selected
  // text of the page would cut the gesture.
  const pointers = new Map();
  frame.addEventListener('dragstart', (event) => event.preventDefault());
  frame.addEventListener('pointerdown', (event) => {
    pointers.set(event.pointerId, pointOf(event));
    frame.setPointerCapture(event.pointerId);
  });
  frame.addEventListener('pointermove', (event) => {
    const before = pointers.get(event.pointerId);
    if (!before) return;
    const now = pointOf(event);
    const other = [...pointers].find(([id]) => id !== event.pointerId)?.[1];
    pointers.set(event.pointerId, now);
    if (!other) {
      show(pan(view, now.x - before.x, now.y - before.y));
      return;
    }
    const spread = (point) => Math.max(1e-3, Math.hypot(point.x - other.x, point.y - other.y));
    show(zoomAt(view, spread(now) / spread(before), { x: (now.x + other.x) / 2, y: (now.y + other.y) / 2 }));
  });
  for (const type of ['pointerup', 'pointercancel']) frame.addEventListener(type, (event) => pointers.delete(event.pointerId));

  frame.addEventListener('keydown', (event) => {
    // Ctrl and + enlarge the page, not the map.
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const move = { ArrowLeft: [KEY_STEP, 0], ArrowRight: [-KEY_STEP, 0], ArrowUp: [0, KEY_STEP], ArrowDown: [0, -KEY_STEP] }[event.key];
    if (move) show(pan(view, move[0], move[1]));
    else if (event.key === '+') show(zoomAt(view, ZOOM_STEP, CENTER));
    else if (event.key === '-') show(zoomAt(view, 1 / ZOOM_STEP, CENTER));
    else return;
    event.preventDefault();
  });
  out.addEventListener('click', () => show(zoomAt(view, 1 / ZOOM_STEP, CENTER)));
  closer.addEventListener('click', () => show(zoomAt(view, ZOOM_STEP, CENTER)));

  // What lives on the map was drawn again by the server.
  sheet.addEventListener('kotbo:replaced', () => {
    drawLife();
    void showGround();
  });
  const timer = setInterval(() => {
    if (!chart.isConnected) clearInterval(timer);
    else if (!document.hidden && shownRevision) sheet.querySelector('[data-revision]').dispatchEvent(new Event('archipelago:refresh'));
  }, REFRESH_MS);
  visitSignal().addEventListener('abort', () => clearInterval(timer), { once: true });

  drawLife();
  show(view);
  void showGround();
}

document.querySelectorAll('[data-archipelago-chart]').forEach(start);
document.addEventListener('kotbo:added', ({ target }) => {
  if (target.matches('[data-archipelago-chart]')) start(target);
  else target.querySelectorAll('[data-archipelago-chart]').forEach(start);
});
