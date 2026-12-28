// `components/archipelago/chart.html`: the map of the sea, which is moved and enlarged,
// and what lives on it, drawn by `chart/`.
import { visitSignal } from 'kotbo/page';
import { applyComputedStyles } from 'kotbo/styles';
import { draw } from './chart/drawings.js';
import { ZOOM_MAX, ZOOM_MIN, coversView, detailArea, pan, zoomAt } from './chart/framing.js';

const ZOOM_STEP = 1.5;
/** Part of the frame an arrow goes through. */
const KEY_STEP = 0.1;
const CENTER = { x: 0.5, y: 0.5 };
/** The map follows the players as long as the page is looked at. */
const REFRESH_MS = 20_000;
/** The detail waits for the gesture to settle. */
const DETAIL_DELAY_MS = 300;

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
