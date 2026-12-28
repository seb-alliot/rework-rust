// `components/studio/sticker.html`. A copy of the layers is kept before each gesture, 50 at
// most, for Ctrl + Z and Ctrl + Y; the arrows move the layer picked, Delete removes it.
import { imported } from 'kotbo/image-picker';
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { bindFields, showFields } from 'kotbo/studio-bound-fields';
import { addressOf } from 'kotbo/studio-image-files';
import { STICKER_SIZE, boundsOf, isDrawn, newStickerId, newStickerLayer, stickerSvg } from 'kotbo/studio-sticker-drawing';

const MOST_KEPT = 50;
const LARGEST_SIDE = 1024;
const STEM = 18;
const MAGNET = 4;
const RIGHT_ANGLES = [0, 90, 180, 270, 360, -90, -180];
const ARROWS = { ArrowLeft: ['x', -1], ArrowRight: ['x', 1], ArrowUp: ['y', -1], ArrowDown: ['y', 1] };
const within = (value, least, most) => Math.min(most, Math.max(least, value));

/** What the corner at the top left is at, once the layer is turned. */
function cornerOf({ x, y, rot }, { w, h }, side = -1) {
  const angle = (rot * Math.PI) / 180;
  return {
    x: x + side * ((w / 2) * Math.cos(angle) - (h / 2) * Math.sin(angle)),
    y: y + side * ((w / 2) * Math.sin(angle) + (h / 2) * Math.cos(angle)),
  };
}

function start(root) {
  const said = JSON.parse(root.dataset.texts);
  const most = Number(root.dataset.sticker);
  const part = (name) => root.querySelector(`[data-${name}]`);
  const [overlay, list, file] = ['overlay', 'layers', 'file'].map(part);
  const past = [];
  let future = [];
  let held = null;
  const state = {
    layers: [newStickerLayer('text', { text: 'GG', size: 130 })],
    selectedId: null,
    get selected() { return this.layers.find(({ id }) => id === this.selectedId) ?? null; },
    get count() { return this.layers.length; },
  };

  function keep() {
    past.push(structuredClone(state.layers));
    if (past.length > MOST_KEPT) past.shift();
    future = [];
  }

  function goTo(from, to) {
    const before = from.pop();
    if (!before) return;
    to.push(structuredClone(state.layers));
    state.layers = before;
    if (!state.selected) state.selectedId = null;
  }

  /* What is shown. */
  function boxOf(layer) {
    const box = part('box').content.querySelector('g').cloneNode(true);
    const { w, h } = boundsOf(layer);
    const [area, stem, turn, corner] = box.children;
    const set = (element, attributes) => Object.entries(attributes).forEach(([name, value]) => element.setAttribute(name, value));
    const top = layer.y - h / 2;
    box.dataset.id = layer.id;
    box.classList.toggle('is-picked', layer.id === state.selectedId);
    set(box, { transform: `rotate(${layer.rot} ${layer.x} ${layer.y})` });
    set(area, { x: layer.x - w / 2, y: top, width: w, height: h });
    set(stem, { x1: layer.x, y1: top, x2: layer.x, y2: top - STEM });
    set(turn, { cx: layer.x, cy: top - STEM });
    set(corner, { x: layer.x + w / 2 - 6, y: layer.y + h / 2 - 6 });
    return box;
  }

  function rowOf(layer, at) {
    const row = part('row').content.firstElementChild.cloneNode(true);
    const isImage = layer.kind === 'image';
    row.dataset.id = layer.id;
    row.classList.toggle('is-picked', layer.id === state.selectedId);
    row.classList.toggle('is-hidden', layer.hidden);
    row.querySelector('[data-image]').hidden = !isImage;
    if (isImage) row.querySelector('[data-image]').src = layer.src;
    row.querySelector('[data-letter]').hidden = isImage;
    row.querySelector('[data-name]').textContent = isImage ? said.image : layer.text.trim() || said.text;
    row.querySelector('[data-seen]').hidden = layer.hidden;
    row.querySelector('[data-unseen]').hidden = !layer.hidden;
    row.querySelector('[data-does="hide"]').ariaLabel = layer.hidden ? said.show : said.hide;
    row.querySelector('[data-does="front"]').disabled = at === state.layers.length - 1;
    row.querySelector('[data-does="back"]').disabled = at === 0;
    return row;
  }

  function show() {
    // The button just used keeps the focus in the rows drawn again.
    const used = document.activeElement?.closest('[data-layers] [data-does]');
    const usedIn = used?.closest('li').dataset.id;
    showFields(root, state);
    part('count').textContent = state.layers.length;
    overlay.replaceChildren(...state.layers.filter(({ hidden }) => !hidden).map(boxOf));
    list.replaceChildren(...state.layers.map(rowOf).reverse());
    if (used) list.querySelector(`[data-id="${usedIn}"] [data-does="${used.dataset.does}"]`)?.focus();
    for (const button of root.querySelectorAll('[data-adds]')) button.disabled = state.layers.length >= most;
    root.querySelector('[data-does="undo"]').disabled = !past.length;
    root.querySelector('[data-does="redo"]').disabled = !future.length;
    const svg = stickerSvg(state.layers);
    part('drawn').src = addressOf(svg);
    root.dispatchEvent(new CustomEvent('studio:sticker', { bubbles: true, detail: { svg, isEmpty: !state.layers.some(isDrawn) } }));
  }

  /* The layers. */
  function add(layer) {
    keep();
    state.layers.push(layer);
    state.selectedId = layer.id;
  }

  function remove() {
    keep();
    state.layers = state.layers.filter((layer) => layer !== state.selected);
    state.selectedId = null;
  }

  function reorder(layer, by) {
    keep();
    const from = state.layers.indexOf(layer);
    state.layers.splice(from, 1);
    state.layers.splice(from + by, 0, layer);
  }

  async function addImage(chosen) {
    const { address, error } = await imported(chosen, LARGEST_SIDE);
    const image = Object.assign(new Image(), { src: address ?? '' });
    if (error || await image.decode().then(() => false, () => true)) return notices.error(said.unreadable);
    const scale = (STICKER_SIZE * 0.75) / Math.max(image.naturalWidth, image.naturalHeight);
    add(newStickerLayer('image', { src: address, w: image.naturalWidth * scale, h: image.naturalHeight * scale }));
    show();
  }

  const DOES = {
    text: () => add(newStickerLayer('text', { text: said.new_text })),
    image: () => file.click(),
    undo: () => goTo(past, future),
    redo: () => goTo(future, past),
    pick: (layer) => { state.selectedId = layer.id; },
    hide: (layer) => { layer.hidden = !layer.hidden; },
    front: (layer) => reorder(layer, 1),
    back: (layer) => reorder(layer, -1),
    double: ({ x, y, ...layer }) => add({ ...layer, id: newStickerId(), x: x + 14, y: y + 14 }),
    remove,
  };
  root.addEventListener('click', ({ target }) => {
    const button = target.closest('[data-does]');
    if (!button) return;
    const id = button.closest('li')?.dataset.id ?? state.selectedId;
    DOES[button.dataset.does](state.layers.find((layer) => layer.id === id));
    show();
  });
  file.addEventListener('change', () => {
    if (file.files[0]) addImage(file.files[0]);
    file.value = '';
  });

  /* The drawing. */
  const pointOf = ({ clientX, clientY }) => new DOMPoint(clientX, clientY).matrixTransform(overlay.getScreenCTM().inverse());

  overlay.addEventListener('pointerdown', (event) => {
    const id = event.target.closest('g')?.dataset.id;
    state.selectedId = id ?? null;
    const layer = state.selected;
    if (layer) {
      const point = pointOf(event);
      const bounds = boundsOf(layer);
      keep();
      held = { does: event.target.dataset.holds, away: { x: layer.x - point.x, y: layer.y - point.y }, corner: cornerOf(layer, bounds), bounds, size: layer.size, w: layer.w, h: layer.h };
      overlay.setPointerCapture(event.pointerId);
    }
    show();
  });
  overlay.addEventListener('pointermove', (event) => {
    const layer = state.selected;
    if (!held || !layer) return;
    const point = pointOf(event);
    if (held.does === 'move') {
      layer.x = Math.round(within(point.x + held.away.x, 0, STICKER_SIZE));
      layer.y = Math.round(within(point.y + held.away.y, 0, STICKER_SIZE));
    } else if (held.does === 'rotate') {
      const angle = (Math.atan2(point.y - layer.y, point.x - layer.x) * 180) / Math.PI + 90;
      const turned = RIGHT_ANGLES.find((right) => Math.abs(angle - right) < MAGNET) ?? angle;
      layer.rot = Math.round(((turned % 360) + 360) % 360);
    } else {
      const { corner, bounds } = held;
      let scale = Math.max(0.1, Math.hypot(point.x - corner.x, point.y - corner.y) / Math.hypot(bounds.w, bounds.h));
      if (layer.kind === 'text') {
        layer.size = Math.round(within(held.size * scale, 12, 300));
        scale = layer.size / held.size;
      } else {
        layer.w = Math.max(16, held.w * scale);
        layer.h = Math.max(16, held.h * scale);
        scale = layer.w / held.w;
      }
      // The center follows, for the opposite corner to stay in place.
      Object.assign(layer, cornerOf({ ...corner, rot: layer.rot }, { w: bounds.w * scale, h: bounds.h * scale }, 1));
    }
    show();
  });
  for (const type of ['pointerup', 'pointercancel']) overlay.addEventListener(type, () => { held = null; });

  /* The fields: a copy at the start of each writing or sliding. */
  const fields = part('fields');
  fields.addEventListener('pointerdown', keep, { capture: true });
  fields.addEventListener('focusin', ({ target }) => { if (target.type === 'text') keep(); });
  bindFields(root, state, show);

  root.addEventListener('keydown', (event) => {
    const { key, shiftKey, repeat, target } = event;
    if (target.closest('input, textarea')) return;
    const letter = key.toLowerCase();
    if (event.ctrlKey || event.metaKey) {
      if (letter === 'z') DOES[shiftKey ? 'redo' : 'undo']();
      else if (letter === 'y') DOES.redo();
      else return;
    } else {
      const layer = state.selected;
      const arrow = ARROWS[key];
      if (!layer) return;
      if (arrow) {
        if (!repeat) keep();
        layer[arrow[0]] += arrow[1] * (shiftKey ? 10 : 1);
      } else if (key === 'Delete' || key === 'Backspace') remove();
      else return;
    }
    event.preventDefault();
    show();
  });
  show();
}

onPage('[data-sticker]', start);
