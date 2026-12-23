// The home page of a server: how the member lays its blocks out, the layouts they
// keep, and the one a link shares (`?importPreset={token}`).
// The server draws the blocks, `?layout=channels-1-2` answering some of them alone:
// what a block lists depends on its size. Its moves are made here.
import { send } from 'kotbo/send';
import { applyComputedStyles } from 'kotbo/styles';
import { writeDates } from 'kotbo/dates';

const home = document.querySelector('[data-home]');
const grid = home.querySelector('[data-blocks]');
const { api, usual, says } = home.dataset;
const TEXTS = JSON.parse(says);
const presetsApi = `${api}/layout-presets`;
const usualLayout = JSON.parse(usual);
const LARGEST_SPAN = 3;
/** What a handle is dragged for one more column, or one more row. */
const DRAGGED = { colSpan: 280, rowSpan: 200 };
const SAID_FOR = 4000;
const isPhone = matchMedia('(max-width: 767px)');

let layout = JSON.parse(home.dataset.layout);
/** What « Annuler » goes back to: the layout, and its blocks. */
let before;

const blocks = () => [...grid.querySelectorAll('[data-block]')];
const blockOf = (id) => blocks().find((block) => block.dataset.block === id);
const itemOf = (id) => layout.find((item) => item.id === id);
const visible = () => layout.filter((item) => item.visible);

let hiding;
function say(text) {
  const zone = home.querySelector('[data-said]');
  // Within the dialog that is open, over which nothing else shows.
  (document.querySelector('dialog[open]') ?? home).append(zone);
  zone.textContent = text;
  zone.hidden = false;
  clearTimeout(hiding);
  hiding = setTimeout(() => { zone.hidden = true; }, SAID_FOR);
}
// It outlives the dialog it was shown in. `close` doesn't bubble.
document.addEventListener('close', () => home.append(document.querySelector('[data-said]')), { capture: true });

/** Every block has its place in it, those it doesn't name hidden at the end. */
function completed(items) {
  const known = new Map(usualLayout.map((item) => [item.id, item]));
  const kept = [];
  for (const { id, colSpan, rowSpan, visible: isShown } of items) {
    if (known.delete(id)) kept.push({ id, colSpan: spanOf(colSpan), rowSpan: spanOf(rowSpan), visible: Boolean(isShown) });
  }
  return [...kept, ...[...known.values()].map((item) => ({ ...item, colSpan: 1, rowSpan: 1, visible: false }))];
}

const spanOf = (span) => Math.min(LARGEST_SPAN, Math.max(1, Math.trunc(span) || 1));

const isDrawnAs = (block, { colSpan, rowSpan }) =>
  block?.dataset.cols === String(colSpan) && block.dataset.rows === String(rowSpan);

let latest = 0;
/** Puts the blocks of the layout in their order, and asks for those that miss or
    that changed size. */
async function draw() {
  const turn = ++latest;
  arrange();
  const missing = visible().filter((item) => !isDrawnAs(blockOf(item.id), item) || blockOf(item.id).dataset.resized !== undefined);
  if (!missing.length) return;
  const asked = missing.map(({ id, colSpan, rowSpan }) => `${id}-${colSpan}-${rowSpan}`).join(',');
  const address = new URL(location.href);
  address.searchParams.set('layout', asked);
  address.searchParams.delete('importPreset');
  address.searchParams.delete('all');
  const response = await fetch(address);
  if (!response.ok) throw new Error(`blocks of the home page: ${response.status}`);
  const drawn = document.createElement('template');
  drawn.innerHTML = await response.text();
  // Another change was made meanwhile: it asks for what it needs itself.
  if (turn !== latest) return;
  for (const block of [...drawn.content.querySelectorAll('[data-block]')]) {
    applyComputedStyles(block);
    writeDates(block);
    const old = blockOf(block.dataset.block);
    if (old) old.replaceWith(block);
    else grid.append(block);
  }
  fillNotes();
  tick();
  arrange();
}

const drawOrSay = () => draw().catch(() => say(document.body.dataset.saveFailed));

function arrange() {
  const shown = visible();
  for (const block of blocks()) if (!shown.some((item) => item.id === block.dataset.block)) block.remove();
  // Moved only when they must be: what is focused stays so.
  shown.map((item) => blockOf(item.id)).filter(Boolean).forEach((block, at) => {
    if (grid.children[at] !== block) grid.insertBefore(block, grid.children[at] ?? null);
  });
  home.querySelector('[data-no-block]').hidden = shown.length > 0 || Boolean(before);
  if (before) blocks().forEach(equip);
  for (const choice of document.querySelectorAll('[data-module]')) {
    const isShown = shown.some((item) => item.id === choice.dataset.module);
    choice.querySelector('[data-is-shown]').hidden = !isShown;
    choice.querySelector('[data-adds]').hidden = isShown;
  }
}

/* Laying it out. */

/** The buttons and the handles of a block. */
function equip(block, at, all) {
  if (!block.querySelector('[data-block-tools]')) {
    block.append(home.querySelector('template[data-tools]').content.cloneNode(true));
    block.querySelector('.home-block__body').inert = true;
  }
  block.draggable = !isPhone.matches;
  block.querySelector('[data-moves="-1"]').disabled = at === 0;
  block.querySelector('[data-moves="1"]').disabled = at === all.length - 1;
  const item = itemOf(block.dataset.block);
  for (const button of block.querySelectorAll('[data-widens]')) {
    const span = item[button.dataset.widens];
    const said = button.dataset.label.replace('{n}', span);
    button.textContent = `${span}${button.dataset.widens === 'colSpan' ? 'c' : 'r'}`;
    button.title = said;
    button.setAttribute('aria-label', said);
  }
}

function showEditing(isEditing) {
  home.classList.toggle('home--editing', isEditing);
  for (const part of home.querySelectorAll('[data-while-editing]')) part.hidden = !isEditing;
  for (const part of home.querySelectorAll('[data-while-reading]')) part.hidden = isEditing;
}

function start() {
  before = { layout: structuredClone(layout), blocks: blocks().map((block) => block.cloneNode(true)) };
  showEditing(true);
  arrange();
}

function stop() {
  before = undefined;
  for (const tool of grid.querySelectorAll('[data-block-tools]')) tool.remove();
  for (const block of blocks()) {
    block.draggable = false;
    block.querySelector('.home-block__body').inert = false;
  }
  showEditing(false);
  arrange();
}

function cancel() {
  latest += 1;
  layout = before.layout;
  grid.replaceChildren(...before.blocks);
  fillNotes();
  stop();
}

async function save() {
  try {
    await send('PUT', `${api}/user-settings`, { bentoLayout: layout });
  } catch ({ reason }) {
    return say(reason ?? document.body.dataset.saveFailed);
  }
  stop();
  say(TEXTS.home_layout_saved);
}

async function reset() {
  try {
    await send('PUT', `${api}/user-settings`, { bentoLayout: null });
  } catch ({ reason }) {
    return say(reason ?? document.body.dataset.saveFailed);
  }
  document.getElementById('home-reset').close();
  layout = structuredClone(usualLayout);
  if (before) stop();
  drawOrSay();
  say(TEXTS.home_layout_reset);
}

/** With the block before or after it on screen: hidden ones may be between. */
function move(id, step) {
  const shown = visible();
  const next = shown[shown.findIndex((item) => item.id === id) + step];
  if (!next) return;
  const [from, to] = [layout.indexOf(itemOf(id)), layout.indexOf(next)];
  [layout[from], layout[to]] = [layout[to], layout[from]];
  arrange();
}

function resize(id, side, span) {
  itemOf(id)[side] = span;
  const block = blockOf(id);
  block.dataset[side === 'colSpan' ? 'cols' : 'rows'] = span;
  // Shown at its new size at once, its content follows.
  block.dataset.resized = '';
  arrange();
}

function add(id) {
  Object.assign(itemOf(id), { visible: true });
  document.getElementById('home-library').close();
  drawOrSay();
  say(TEXTS.home_module_added);
}

/** Shows a layout without saving it. */
function lay(items) {
  layout = completed(items);
  return drawOrSay();
}

let dragged;
grid.addEventListener('dragstart', (event) => {
  const block = event.target.closest?.('[data-block]');
  if (!before || !block) return;
  dragged = block;
  event.dataTransfer.effectAllowed = 'move';
  event.dataTransfer.setData('text/plain', block.dataset.block);
  requestAnimationFrame(() => block.classList.add('home-block--dragged'));
});
const markTarget = (target) => {
  for (const block of blocks()) block.classList.toggle('home-block--target', block === target);
};
grid.addEventListener('dragover', (event) => {
  if (!dragged) return;
  event.preventDefault();
  const over = event.target.closest('[data-block]');
  markTarget(over === dragged ? null : over);
});
grid.addEventListener('dragleave', (event) => {
  if (!grid.contains(event.relatedTarget)) markTarget(null);
});
grid.addEventListener('drop', (event) => {
  if (!dragged) return;
  event.preventDefault();
  const over = event.target.closest('[data-block]');
  if (!over || over === dragged) return;
  const [from, to] = [dragged, over].map((block) => layout.indexOf(itemOf(block.dataset.block)));
  layout.splice(to, 0, ...layout.splice(from, 1));
  arrange();
});
grid.addEventListener('dragend', () => {
  dragged?.classList.remove('home-block--dragged');
  dragged = undefined;
  markTarget(null);
});

grid.addEventListener('pointerdown', (event) => {
  const handle = event.target.closest('[data-stretches]');
  if (!handle) return;
  // Not the start of a drag of the block.
  event.preventDefault();
  const side = handle.dataset.stretches;
  const block = handle.closest('[data-block]');
  const id = block.dataset.block;
  const from = side === 'colSpan' ? event.clientX : event.clientY;
  const span = itemOf(id)[side];
  block.draggable = false;
  handle.setPointerCapture(event.pointerId);
  const stretch = (moved) => {
    const by = (side === 'colSpan' ? moved.clientX : moved.clientY) - from;
    const next = spanOf(Math.max(1, span + Math.round(by / DRAGGED[side])));
    if (next !== itemOf(id)[side]) resize(id, side, next);
  };
  const release = () => {
    handle.removeEventListener('pointermove', stretch);
    arrange();
    if (itemOf(id)[side] !== span) drawOrSay();
  };
  handle.addEventListener('pointermove', stretch);
  handle.addEventListener('lostpointercapture', release, { once: true });
});

/* The layouts the member keeps. */

let presets = [];

function showPresets() {
  const model = document.querySelector('template[data-preset]').content;
  document.querySelector('[data-presets]').replaceChildren(...presets.map((preset) => {
    const row = model.cloneNode(true).firstElementChild;
    row.dataset.id = preset.id;
    row.querySelector('[data-name]').textContent = preset.name;
    row.querySelector('[data-description]').textContent = preset.description ?? '';
    const count = Array.isArray(preset.layout) ? preset.layout.length : '?';
    const day = new Date(preset.createdAt).toLocaleDateString(document.documentElement.lang);
    row.querySelector('[data-detail]').textContent = `${TEXTS.home_preset_blocks.replace('{n}', count)} · ${day}`;
    return row;
  }));
  document.querySelector('[data-no-preset]').hidden = presets.length > 0;
}

async function loadPresets() {
  const response = await fetch(presetsApi, { headers: { Accept: 'application/json' } });
  if (!response.ok) throw new Error(`layouts: ${response.status}`);
  ({ presets } = await response.json());
  showPresets();
}

function download(name, content) {
  const url = URL.createObjectURL(new Blob([JSON.stringify(content, null, 2)], { type: 'application/json' }));
  Object.assign(document.createElement('a'), { href: url, download: name }).click();
  URL.revokeObjectURL(url);
}

/** What the buttons of a kept layout do, and what to say when it fails. */
const PRESET_ACTIONS = {
  async apply(preset, path) {
    const { layout: applied } = await send('POST', `${path}/apply`);
    await lay(applied);
    // It is saved already: « Annuler » comes back to it.
    if (before) before = { layout: structuredClone(layout), blocks: blocks().map(bare) };
    document.getElementById('home-presets').close();
    say(TEXTS.home_preset_applied);
  },
  /** Opened by anyone on their own server: `/` leads each to theirs. */
  async share(preset, path) {
    const { shareToken } = await send('POST', `${path}/share`);
    await navigator.clipboard.writeText(`${location.origin}/?importPreset=${shareToken}`);
    say(TEXTS.home_link_copied);
  },
  export({ name, description, layout: kept }) {
    download(`preset-${name.replace(/\s+/g, '-').toLowerCase()}.json`, { name, description: description || '', layout: kept });
    say(TEXTS.home_preset_exported);
  },
  async remove(preset, path) {
    await send('DELETE', path);
    presets = presets.filter((kept) => kept !== preset);
    showPresets();
  },
};
const PRESET_FAILURES = { apply: 'home_preset_apply_error', share: 'home_share_error', remove: 'home_delete_error' };

/** A block as it was before it was equipped. */
function bare(block) {
  const copy = block.cloneNode(true);
  for (const tool of copy.querySelectorAll('[data-block-tools]')) tool.remove();
  return copy;
}

async function keep(form) {
  const name = form.elements.name.value.trim();
  if (!name) return say(TEXTS.home_name_required);
  try {
    const { preset } = await send('POST', presetsApi, { name, description: form.elements.description.value.trim(), layout: visible() });
    presets = [preset, ...presets];
    showPresets();
    form.reset();
    say(TEXTS.home_preset_saved);
  } catch {
    say(TEXTS.home_preset_save_error);
  }
}

async function importWritten(form) {
  const written = form.elements.written.value.trim();
  if (!written) return;
  try {
    const { name, description, layout: items } = JSON.parse(written);
    if (!name || !Array.isArray(items)) return say(TEXTS.home_invalid_format);
    const { preset } = await send('POST', `${presetsApi}/import`, { name, description: description || TEXTS.home_imported_label, layout: items });
    presets = [preset, ...presets];
    showPresets();
    form.reset();
    say(TEXTS.home_preset_imported);
  } catch {
    say(TEXTS.home_json_import_error);
  }
}

/** Keeps the layout of a link among the member's own, and shows it: it is theirs once
    they save it. */
async function importShared(token) {
  const response = await fetch(`/api/dashboard/presets/shared/${encodeURIComponent(token)}`, { headers: { Accept: 'application/json' } });
  if (!response.ok) throw new Error(`shared preset: ${response.status}`);
  const { preset: shared } = await response.json();
  if (!Array.isArray(shared?.layout)) return;
  await send('POST', `${presetsApi}/import`, {
    name: shared.name,
    description: shared.description || TEXTS.home_imported_via_link,
    layout: shared.layout,
  });
  await lay(shared.layout);
  say(TEXTS.home_preset_imported_applied.replace('{name}', () => shared.name));
}

const ACTIONS = {
  'starts-layout': start,
  'starts-layout-empty': () => {
    start();
    document.getElementById('home-library').showModal();
  },
  'cancels-layout': cancel,
  'saves-layout': save,
  'resets-layout': reset,
  'exports-layout': () => {
    download('layout-courant.json', { name: TEXTS.home_my_layout, description: TEXTS.home_current_export, layout: visible() });
    say(TEXTS.home_layout_exported);
  },
};

document.addEventListener('click', ({ target }) => {
  const button = target.closest('button');
  if (!button) return;
  const { does, moves, widens, hides, adds, laysOut, name, opens, presetDoes } = button.dataset;
  const id = button.closest('[data-block]')?.dataset.block;
  if (does) ACTIONS[does]?.();
  else if (moves) move(id, Number(moves));
  else if (widens) {
    resize(id, widens, (itemOf(id)[widens] % LARGEST_SPAN) + 1);
    drawOrSay();
  } else if (hides !== undefined) {
    itemOf(id).visible = false;
    arrange();
  } else if (adds) add(adds);
  else if (laysOut) {
    lay(JSON.parse(laysOut));
    document.getElementById('home-presets').close();
    say(TEXTS.home_template_applied.replace('{name}', () => name));
  } else if (opens === 'home-presets') loadPresets().catch(() => showPresets());
  else if (presetDoes) {
    const preset = presets.find((kept) => kept.id === button.closest('[data-id]').dataset.id);
    Promise.resolve(PRESET_ACTIONS[presetDoes](preset, `${presetsApi}/${encodeURIComponent(preset.id)}`))
      .catch(() => say(TEXTS[PRESET_FAILURES[presetDoes]]));
  }
});

document.addEventListener('submit', (event) => {
  const { keepsPreset, importsPreset } = event.target.dataset;
  if (keepsPreset === undefined && importsPreset === undefined) return;
  event.preventDefault();
  if (keepsPreset !== undefined) keep(event.target);
  else importWritten(event.target);
});

/* What the blocks do by themselves. */

const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';
const CLOCK = {
  time: (now) => now.toLocaleTimeString(LANGUAGE),
  date: (now) => now.toLocaleDateString(LANGUAGE, { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' }),
};

function tick() {
  const now = new Date();
  for (const part of grid.querySelectorAll('[data-clock]')) part.textContent = CLOCK[part.dataset.clock](now);
}

/** The notes stay on this device. */
function fillNotes() {
  for (const notes of grid.querySelectorAll('[data-kept-as]')) notes.value = localStorage.getItem(notes.dataset.keptAs) ?? '';
}
grid.addEventListener('input', ({ target }) => {
  if (target.dataset.keptAs) localStorage.setItem(target.dataset.keptAs, target.value);
});

fillNotes();
tick();
setInterval(tick, 1000);

const token = new URLSearchParams(location.search).get('importPreset');
if (token) {
  importShared(token)
    .catch((failure) => console.warn('Failed to import preset from URL', failure))
    .finally(() => history.replaceState({}, '', location.pathname));
}
