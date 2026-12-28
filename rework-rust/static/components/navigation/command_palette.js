// The search palette (`components/navigation/command_palette.html`): opened by
// Ctrl K, `/` or a `[data-opens-palette]`, it asks for its rows once, then
// searches them here. Also keeps the pages visited last, and opens the window
// that writes to Kotbo's team (`[data-opens-feedback]`), which comes with them.
import { onPage, onPart } from 'kotbo/page';
import { contentScore, fuzzyScore, isTab, normalize, score } from 'kotbo/palette-search';
import { notices } from 'kotbo/notices';
import { read } from 'kotbo/read';

/** The keys of the Svelte dashboard. */
const RECENTS_KEY = 'nav_recents';
const SERVER_KEY = 'kotbo_guild_id';
const MOST_RECENTS = 6;
const MOST_SUGGESTED = 5;
const MOST_GUESSED = 8;

/** The palette of the page, and its parts. */
let palette;
let field;
let found;
let none;

let loading;
/** `{ element, label, about, group, words, path, does }`, once loaded. */
let rows = [];
let kept;
let index;
let selected = 0;

function readRecents() {
  try {
    const paths = JSON.parse(localStorage.getItem(RECENTS_KEY) ?? '[]');
    return Array.isArray(paths) ? paths : [];
  } catch {
    return [];
  }
}

/** The page shown, as the menu writes its address. */
function noteVisit() {
  const { guild } = document.body.dataset;
  const path = guild && location.pathname.replace(`/dashboard/${guild}`, '');
  if (!path?.startsWith('/') || path === '/') return;
  localStorage.setItem(RECENTS_KEY, JSON.stringify([path, ...readRecents().filter((other) => other !== path)].slice(0, MOST_RECENTS)));
}

async function readRows() {
  const mine = palette;
  const guild = document.body.dataset.guild || localStorage.getItem(SERVER_KEY);
  const content = guild
    ? await read(`/dashboard/${encodeURIComponent(guild)}/palette`, { as: 'page' }).catch(() => read('/palette', { as: 'page' }))
    : await read('/palette', { as: 'page' });
  // Another page is there, with a palette of its own.
  if (palette !== mine) return;
  kept = content.querySelector('[data-palette-rows]').dataset;
  rows = [...content.querySelectorAll('.palette__row')].map((element) => ({
    element: document.adoptNode(element),
    label: element.querySelector('.palette__label').textContent,
    about: normalize(element.querySelector('.palette__about').textContent),
    group: normalize(element.dataset.group),
    words: normalize(element.dataset.words),
    path: element.dataset.path,
    does: element.dataset.does,
    title: element.dataset.group,
  }));
  document.body.append(document.adoptNode(content.getElementById('feedback')));
}

const load = () => {
  loading ??= readRows().catch((failure) => {
    loading = undefined;
    throw failure;
  });
  return loading;
};

/** Without the theme already on, nor what is only for an empty search. */
function searched() {
  const theme = document.documentElement.classList.contains('dark') ? 'dark' : 'light';
  return rows.filter(({ does }) => does !== 'missing' && does !== theme);
}

const pageAt = (path) => rows.find((row) => row.path && row.path === path);
const pagesAt = (paths) => paths.map(pageAt).filter(Boolean);

/** Before anything is typed: what the member opens again. */
function suggested() {
  const pinned = pagesAt(JSON.parse(kept.pinned)).slice(0, MOST_SUGGESTED);
  const recent = pagesAt(readRecents()).filter((row) => !pinned.includes(row)).slice(0, MOST_SUGGESTED);
  const groups = new Map();
  if (pinned.length) groups.set(kept.groupPinned, pinned);
  if (recent.length) groups.set(kept.groupRecent, recent);
  if (!groups.size) {
    const general = rows.filter((row) => row.path && row.title === kept.general);
    if (general.length) groups.set(kept.general, general);
  }
  return groups;
}

/** What is pinned or was opened lately comes first among equals. */
function habits() {
  const bonus = new Map();
  pagesAt(readRecents()).forEach((row, at) => bonus.set(row, 6 - at));
  for (const row of pagesAt(JSON.parse(kept.pinned))) bonus.set(row, (bonus.get(row) ?? 0) + 5);
  return bonus;
}

function ranked(asked) {
  const bonus = habits();
  const best = (valueOf) => searched()
    .map((row) => ({ row, value: valueOf(row) }))
    .filter(({ value }) => value > 0)
    .sort((one, other) => other.value - one.value);
  const exact = best((row) => {
    let value = score(row, asked);
    if (!value && index && row.path && !isTab(row)) value = contentScore(index, row.path, asked);
    return value && value + (bonus.get(row) ?? 0);
  });
  return exact.length ? exact : best((row) => fuzzyScore(row, asked)).slice(0, MOST_GUESSED);
}

/** The groups to show, in the order of their best row. */
function groupsFor(asked) {
  if (!asked) return suggested().set(kept.actions, searched().filter(({ title }) => title === kept.actions));
  const answers = ranked(asked);
  if (!answers.length) {
    const missing = rows.find(({ does }) => does === 'missing');
    return suggested().set(missing.title, [missing]);
  }
  const groups = new Map();
  for (const { row } of answers) groups.set(row.title, [...(groups.get(row.title) ?? []), row]);
  return groups;
}

const shown = () => [...found.querySelectorAll('.palette__row')];

function select(at, { scrolls = true } = {}) {
  const all = shown();
  selected = Math.max(0, Math.min(at, all.length - 1));
  for (const [place, row] of all.entries()) row.setAttribute('aria-selected', String(place === selected));
  if (all[selected]) field.setAttribute('aria-activedescendant', all[selected].id);
  else field.removeAttribute('aria-activedescendant');
  if (scrolls) all[selected]?.scrollIntoView({ block: 'nearest' });
}

/** A page suggested again only says it is one. */
function drawn(row, isSuggested) {
  const element = row.element.cloneNode(true);
  if (isSuggested && row.path) element.querySelector('.palette__about').textContent = kept.page;
  if (row.does === 'missing') element.querySelector('.palette__label').textContent = row.label.replace('{query}', () => field.value.trim());
  return element;
}

function draw() {
  if (!kept) return;
  const asked = normalize(field.value);
  const groups = groupsFor(asked);
  const isEmpty = Boolean(asked) && [...groups.values()].flat().some(({ does }) => does === 'missing');
  none.hidden = !isEmpty;
  none.textContent = isEmpty ? none.dataset.none.replace('{query}', () => field.value.trim()) : '';
  found.replaceChildren(...[...groups].map(([title, members]) => {
    const group = Object.assign(document.createElement('div'), { className: 'palette__group' });
    group.setAttribute('role', 'group');
    group.setAttribute('aria-label', title);
    group.append(Object.assign(document.createElement('p'), { textContent: title }), ...members.map((row) => drawn(row, !asked || isEmpty)));
    return group;
  }));
  for (const [at, row] of shown().entries()) row.id = `palette-row-${at}`;
  select(0);
}

/** For `page_usage.js`: never what is searched for. */
const counts = (dimension) => document.dispatchEvent(new CustomEvent('kotbo:counts', { detail: { event: 'palette', dimension } }));
let settled;

const isHere = () => Boolean(palette?.isConnected);

async function open() {
  if (!isHere() || palette.open) return;
  const opened = palette;
  counts('open');
  field.value = '';
  found.replaceChildren();
  none.hidden = true;
  palette.showModal();
  try {
    await load();
    if (palette === opened) draw();
  } catch {
    if (palette !== opened) return;
    palette.close();
    notices.error(document.body.dataset.saveFailed);
  }
}

async function openFeedback() {
  palette?.close();
  try {
    await load();
    document.getElementById('feedback').showModal();
  } catch {
    notices.error(document.body.dataset.saveFailed);
  }
}

/** The words of the pages: a large file, for the first search only. */
async function readIndex() {
  if (index !== undefined || !normalize(field.value)) return;
  index = null;
  try {
    index = await read(palette.dataset.index);
    draw();
  } catch {
    index = undefined;
  }
}

/** Its rows are those of the server the page is about. */
function forget() {
  loading = undefined;
  rows = [];
  kept = undefined;
  document.getElementById('feedback')?.remove();
}

onPart('#command-palette', (dialog) => {
  forget();
  palette = dialog;
  field = palette.querySelector('input');
  found = palette.querySelector('#palette-found');
  none = palette.querySelector('[data-none]');
  field.addEventListener('input', () => {
    draw();
    // Once the typing stops, whether it found something.
    clearTimeout(settled);
    if (field.value.trim().length >= 2) settled = setTimeout(() => palette.open && counts(none.hidden ? 'search_hit' : 'search_empty'), 800);
    readIndex();
  });
  field.addEventListener('keydown', (event) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step) {
      event.preventDefault();
      select(selected + step);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      shown()[selected]?.click();
    }
  });
  found.addEventListener('mousemove', ({ target }) => {
    const at = shown().indexOf(target.closest('.palette__row'));
    if (at >= 0 && at !== selected) select(at, { scrolls: false });
  });
  palette.addEventListener('click', ({ target }) => {
    const row = target.closest('.palette__row');
    if (row) counts(`select:${row.dataset.group}`);
    if (target === palette || row) palette.close();
  });
});

document.addEventListener('click', ({ target }) => {
  if (target.closest('[data-opens-palette]')) open();
  else if (target.closest('[data-opens-feedback]')) openFeedback();
});
document.addEventListener('pointerover', ({ target }) => {
  if (target.closest?.('[data-opens-palette], [data-opens-feedback]')) load().catch(() => null);
});
// After the page's own shortcuts: the inbox of the tickets has its `/`.
addEventListener('keydown', (event) => {
  if (event.defaultPrevented) return;
  const isShortcut = (event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k';
  const isSlash = event.key === '/' && !palette?.open && !document.activeElement?.matches('input, textarea, select, [contenteditable="true"]');
  if (!isHere() || (!isShortcut && !isSlash)) return;
  event.preventDefault();
  if (palette.open) palette.close();
  else open();
});

if (/Mac|iPhone|iPad|iPod/.test(navigator.platform || navigator.userAgent)) {
  onPart('[data-mod-key]', (key) => { key.textContent = '⌘'; });
}
onPage('body', noteVisit);
