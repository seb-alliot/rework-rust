// `components/studio/role_icon.html`: the shape, the layers, and what holds them on the
// preview. Arrows move the one picked by 1, by 10 with Shift; Delete removes it.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { bindFields, showFields } from 'kotbo/studio-bound-fields';
import { cleanName } from 'kotbo/studio-emoji-row-drawing';
import { readIcons, startPicker } from 'kotbo/studio-icon-picker';
import { HEAVIEST, addressOf, base64Of, contentOf, download, painted, pngOf } from 'kotbo/studio-image-files';
import { ICON_SIZE, newId, newLayer, roleIconSvg, shapeMarkup, usualShape } from 'kotbo/studio-role-icon-drawing';

const HALF = ICON_SIZE / 2;
const MAGNET = 4;
const USUAL_COLOR = '#f2f3f5';
const ARROWS = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
const within = (value, least, most) => Math.min(most, Math.max(least, value));

async function start(root) {
  const said = JSON.parse(root.dataset.texts);
  const part = (name) => root.querySelector(`[data-${name}]`);
  const [canvas, list, role] = ['canvas', 'layers', 'role'].map(part);
  const state = {
    step: 'icons',
    adds: false,
    freeSize: false,
    shape: usualShape(),
    layers: [newLayer('icon')],
    get selected() { return this.layers.find(({ id }) => id === this.selectedId) ?? null; },
    get count() { return this.layers.length; },
    get shapeSize() { return this.shape.width; },
    set shapeSize(size) { Object.assign(this.shape, { width: size, height: size }); },
  };
  state.selectedId = state.layers[0].id;
  let icons;
  let svg = '';
  let isBusy = false;
  let held = null;
  let mark = () => {};

  const nameOf = ({ kind, name, text }) => (kind === 'icon' ? name : kind === 'text' ? text : said.image);

  function showButtons() {
    part('applies').disabled = isBusy || !svg || !role.value;
    part('sends-emoji').disabled = isBusy || !svg;
    for (const button of root.querySelectorAll('[data-selected]')) button.disabled = !state.selected;
  }

  /** The boxes and the rows stay the same elements while a layer is held. */
  function match(holder, selector, model, dress) {
    const kept = new Map([...holder.querySelectorAll(selector)].map((element) => [element.dataset.id, element]));
    for (const [at, layer] of state.layers.entries()) {
      let element = kept.get(layer.id);
      if (!element) {
        element = model.content.firstElementChild.cloneNode(true);
        element.dataset.id = layer.id;
      }
      kept.delete(layer.id);
      const now = holder.querySelectorAll(selector)[at];
      if (now !== element) holder.insertBefore(element, now ?? null);
      dress(element, layer, at);
    }
    for (const gone of kept.values()) gone.remove();
  }

  function showLayers() {
    match(list, 'li', part('layer-row'), (row, layer, at) => {
      row.classList.toggle('is-picked', layer.id === state.selectedId);
      row.querySelector('[data-picks]').textContent = layer.kind === 'text' ? `« ${layer.text} »` : nameOf(layer);
      row.querySelector('[data-moves="1"]').disabled = at === state.layers.length - 1;
      row.querySelector('[data-moves="-1"]').disabled = at === 0;
    });
    match(canvas, '.studio-box', part('layer-box'), (box, layer) => {
      const start = (middle) => `${((HALF + middle - layer.size / 2) / ICON_SIZE) * 100}%`;
      const side = `${(layer.size / ICON_SIZE) * 100}%`;
      Object.assign(box.style, { left: start(layer.x), top: start(layer.y), width: side, height: side, transform: `rotate(${layer.rotation}deg)` });
      box.setAttribute('aria-pressed', layer.id === state.selectedId);
      box.ariaLabel = nameOf(layer);
    });
  }

  function show() {
    showFields(root, state);
    part('has-shape').hidden = state.shape.type === 'none';
    for (const tile of root.querySelectorAll('[data-shape]')) tile.setAttribute('aria-pressed', tile.dataset.shape === state.shape.type);
    showLayers();
    svg = icons ? roleIconSvg(state.shape, state.layers, icons) : '';
    for (const preview of root.querySelectorAll('[data-preview]')) {
      preview.hidden = !svg;
      if (svg) preview.src = addressOf(svg);
    }
    mark();
    showButtons();
  }

  function add(layer) {
    state.layers.push(layer);
    state.selectedId = layer.id;
  }

  function double(layer) {
    add({ ...structuredClone(layer), id: newId(), x: layer.x + 12, y: layer.y + 12 });
  }

  function remove(layer) {
    state.layers = state.layers.filter((other) => other !== layer);
    if (state.selectedId === layer.id) state.selectedId = state.layers.at(-1)?.id ?? '';
  }

  function move(layer, by) {
    const at = state.layers.indexOf(layer);
    [state.layers[at], state.layers[at + by]] = [state.layers[at + by], layer];
  }

  bindFields(root, state, show);

  /* The preview. */
  canvas.addEventListener('pointerdown', (event) => {
    const box = event.target.closest('.studio-box');
    const layer = box && state.layers.find(({ id }) => id === box.dataset.id);
    if (!layer) return;
    event.preventDefault();
    box.setPointerCapture(event.pointerId);
    box.focus({ preventScroll: true });
    const { left, top, width } = canvas.getBoundingClientRect();
    const scale = width / ICON_SIZE;
    held = {
      layer,
      scale,
      does: event.target.dataset.holds ?? 'move',
      from: { x: event.clientX, y: event.clientY },
      at: { x: layer.x, y: layer.y },
      center: { x: left + (HALF + layer.x) * scale, y: top + (HALF + layer.y) * scale },
    };
    state.selectedId = layer.id;
    state.step = 'layers';
    show();
  });
  canvas.addEventListener('pointermove', (event) => {
    if (!held) return;
    const { layer, does, from, at, center, scale } = held;
    const away = { x: event.clientX - center.x, y: event.clientY - center.y };
    if (does === 'move') {
      for (const axis of ['x', 'y']) {
        const moved = within(at[axis] + (event[axis === 'x' ? 'clientX' : 'clientY'] - from[axis]) / scale, -HALF, HALF);
        // The middle draws it.
        const isMiddle = Math.abs(moved) < MAGNET;
        layer[axis] = isMiddle ? 0 : Math.round(moved);
        root.querySelector(`[data-guide="${axis}"]`).hidden = !isMiddle;
      }
    } else if (does === 'resize') {
      // A corner is `size × √2 / 2` away from the center.
      layer.size = Math.round(within((Math.hypot(away.x, away.y) * 2) / Math.SQRT2 / scale, 16, ICON_SIZE));
    } else {
      const angle = (Math.atan2(away.y, away.x) * 180) / Math.PI + 90;
      const turned = ((((angle + 180) % 360) + 360) % 360) - 180;
      layer.rotation = event.shiftKey ? Math.round(turned / 15) * 15 : Math.round(turned);
    }
    show();
  });
  for (const type of ['pointerup', 'pointercancel']) {
    canvas.addEventListener(type, () => {
      held = null;
      for (const guide of root.querySelectorAll('[data-guide]')) guide.hidden = true;
    });
  }
  canvas.addEventListener('focusin', ({ target }) => {
    if (held || !target.dataset.id || target.dataset.id === state.selectedId) return;
    state.selectedId = target.dataset.id;
    show();
  });
  canvas.addEventListener('keydown', (event) => {
    const layer = state.layers.find(({ id }) => id === event.target.dataset.id);
    if (!layer) return;
    const arrow = ARROWS[event.key];
    if (arrow) {
      const by = event.shiftKey ? 10 : 1;
      layer.x = within(layer.x + arrow[0] * by, -HALF, HALF);
      layer.y = within(layer.y + arrow[1] * by, -HALF, HALF);
    } else if (event.key === 'Delete' || event.key === 'Backspace') remove(layer);
    else return;
    event.preventDefault();
    show();
  });

  /* The lists. */
  root.addEventListener('studio:icon', ({ detail: name }) => {
    if (!state.adds && state.selected?.kind === 'icon') state.selected.name = name;
    else add(newLayer('icon', { name }));
    if (!state.adds) state.step = 'layers';
    show();
  });
  part('adds-image').addEventListener('change', async ({ target }) => {
    const [file] = target.files;
    if (!file) return;
    if (!file.type.startsWith('image/')) notices.error(said.not_image);
    else {
      add(newLayer('image', { image: await contentOf(file), size: 150 }));
      show();
    }
    target.value = '';
  });
  root.addEventListener('click', ({ target }) => {
    const on = (name) => target.closest(`[data-${name}]`);
    const row = target.closest('[data-layers] > li');
    const layer = row ? state.layers.find(({ id }) => id === row.dataset.id) : state.selected;
    const does = on('selected')?.dataset.selected;
    if (on('shape')) state.shape.type = on('shape').dataset.shape;
    else if (on('adds-text')) {
      add(newLayer('text'));
      state.step = 'layers';
    } else if (row && on('picks')) state.selectedId = layer.id;
    else if (row && on('moves')) move(layer, Number(on('moves').dataset.moves));
    else if (does === 'center') Object.assign(layer, { x: 0, y: 0 });
    else if (does === 'double' || (row && on('doubles'))) double(layer);
    else if (does === 'remove' || (row && on('removes'))) remove(layer);
    else return;
    show();
  });

  /* What becomes of it. */
  async function png() {
    const blob = await painted(addressOf(svg), ICON_SIZE, ICON_SIZE).then(pngOf).catch(() => null);
    if (!blob) notices.error(said.unrendered);
    else if (blob.size > HEAVIEST) notices.error(said.too_heavy);
    else return blob;
    return null;
  }

  async function during(button, work) {
    isBusy = true;
    button.setAttribute('aria-busy', 'true');
    showButtons();
    try {
      const blob = await png();
      if (blob) await work(blob);
    } catch ({ reason }) {
      notices.error(typeof reason === 'string' ? reason : said.failed);
    }
    isBusy = false;
    button.removeAttribute('aria-busy');
    showButtons();
  }

  part('applies').addEventListener('click', ({ currentTarget }) => during(currentTarget, async (blob) => {
    const { value: roleId, selectedOptions: [{ textContent: name }] } = role;
    await send('POST', root.dataset.roleImage, { roleId, mimeType: blob.type, data: await base64Of(blob) });
    notices.success(said.role_done.replace('{name}', name));
  }));
  part('sends-emoji').addEventListener('click', ({ currentTarget }) => during(currentTarget, async (blob) => {
    const name = cleanName(part('emoji-name').value).slice(0, 32) || 'role_icon';
    const { created } = await send('POST', root.dataset.emojis, { name, mimeType: blob.type, data: await base64Of(blob) });
    notices.success(said.emoji_done.replace('{mention}', created?.mention ?? name));
  }));
  part('downloads').addEventListener('click', async () => {
    const blob = await png();
    if (blob) download(blob, 'role-icon.png');
  });

  function showRole() {
    const [option] = role.selectedOptions;
    const { color } = option.dataset;
    part('named').style.color = role.value && color && color !== '#000000' ? color : USUAL_COLOR;
    part('named').lastElementChild.textContent = role.value ? option.textContent : 'Captain Astro';
    showButtons();
  }
  role.addEventListener('change', showRole);

  for (const tile of root.querySelectorAll('[data-shape] svg')) {
    tile.innerHTML = shapeMarkup({ ...usualShape(), type: tile.parentElement.dataset.shape, scale: 96 }, 'currentColor');
  }
  show();
  showRole();
  try {
    icons = await readIcons(root.dataset.icons);
  } catch {
    return notices.error(said.unrendered);
  }
  mark = startPicker(root.querySelector('[data-icon-picker]'), icons, () => (!state.adds && state.selected?.kind === 'icon' ? state.selected.name : ''));
  show();
}

document.querySelectorAll('[data-role-image]').forEach(start);
document.addEventListener('kotbo:added', ({ target }) => {
  const root = target.matches('[data-role-image]') ? target : target.querySelector('[data-role-image]');
  if (root) start(root);
});
