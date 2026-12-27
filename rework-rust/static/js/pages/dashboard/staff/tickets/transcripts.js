// The transcripts of `components/tickets/transcripts.html`.
//   The search asks the server a moment after the last key, and puts its list in
//   place of `#ticket-transcripts`; Enter opens the first, Escape empties it,
//   Ctrl or Cmd + F goes to it. The filter by type counts the rows shown.
//   `[data-more]` adds the next ones. The words looked for are highlighted.
//   The reader looks in its conversation as it is typed, 200 messages at a time.
import { onPage, onPart } from 'kotbo/page';
import { openPage } from 'kotbo/show';

const WAIT = 300;
const PAGE_SIZE = 200;
const HIGHLIGHT = 'tkr-hit';
const isMac = /Mac|iPhone|iPad/.test(navigator.platform);

/** Those of the list shown: the page may be drawn again. */
let search;
let clear;
let key;
let filter;
let type = '';
const list = () => document.getElementById('ticket-transcripts');
const rows = () => [...(list()?.querySelectorAll('[data-items] > [data-type]') ?? [])];

/* The words looked for, painted without touching the text. */
const painted = new Map();

function rangesIn(root, query) {
  const needle = query.trim().toLowerCase();
  const ranges = [];
  if (!needle) return ranges;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const haystack = node.data.toLowerCase();
    for (let from = haystack.indexOf(needle); from !== -1; from = haystack.indexOf(needle, from + needle.length)) {
      const range = document.createRange();
      range.setStart(node, from);
      range.setEnd(node, from + needle.length);
      ranges.push(range);
    }
  }
  return ranges;
}

function paint(root, query) {
  painted.set(root, rangesIn(root, query));
  for (const kept of painted.keys()) if (!kept.isConnected) painted.delete(kept);
  if (!globalThis.CSS?.highlights || typeof Highlight === 'undefined') return;
  const ranges = [...painted.values()].flat();
  if (ranges.length) CSS.highlights.set(HIGHLIGHT, new Highlight(...ranges));
  else CSS.highlights.delete(HIGHLIGHT);
}

/* The list. */
function apply() {
  const all = rows();
  const value = filter.value;
  type = value;
  const shown = all.filter((row) => {
    row.hidden = Boolean(value) && row.dataset.type !== value;
    return !row.hidden;
  });
  for (const option of filter.options) {
    const count = all.filter((row) => !option.value || row.dataset.type === option.value).length;
    option.textContent = option.dataset.label.replace('{count}', count);
  }
  const part = list();
  const none = part?.querySelector('[data-list-none]');
  if (none) none.hidden = shown.length > 0;
  const head = part?.querySelector('.tk-transcripts__head');
  if (head) head.hidden = shown.length === 0;
  for (const hits of part?.querySelectorAll('[data-highlights]') ?? []) paint(hits, hits.dataset.highlights);
}

let turn = 0;

async function read(address) {
  const response = await fetch(address);
  if (!response.ok) throw new Error(`${address}: ${response.status}`);
  return new DOMParser().parseFromString(await response.text(), 'text/html');
}

function shown(fresh) {
  for (const event of ['kotbo:replaced', 'kotbo:added']) fresh.dispatchEvent(new Event(event, { bubbles: true }));
  apply();
}

/** Asks the server for the list of `query`. */
async function ask(query) {
  const now = ++turn;
  const address = `${location.pathname}${query ? `?${new URLSearchParams({ q: query })}` : ''}`;
  list()?.setAttribute('aria-busy', 'true');
  try {
    const fresh = (await read(address)).getElementById('ticket-transcripts');
    if (now !== turn || !fresh) return;
    list().replaceWith(fresh);
    history.replaceState(null, '', address);
    shown(fresh);
  } catch {
    if (now === turn) openPage(address);
  }
}

let timer;

function typed() {
  clear.hidden = !search.value;
  key.hidden = Boolean(search.value);
  clearTimeout(timer);
  timer = setTimeout(() => ask(search.value.trim()), WAIT);
}

function reset() {
  search.value = '';
  typed();
  clearTimeout(timer);
  ask('');
  search.focus();
}

function dressList(box) {
  const form = box.querySelector('[data-transcript-search]');
  search = form.querySelector('[data-list-search]');
  clear = form.querySelector('[data-list-clear]');
  key = form.querySelector('[data-list-key]');
  filter = form.querySelector('[data-type-filter]');
  filter.value = type;
  key.textContent = isMac ? '⌘ F' : 'Ctrl F';
  search.addEventListener('input', typed);
  filter.addEventListener('change', apply);
  clear.addEventListener('click', reset);
  form.addEventListener('submit', (event) => {
    event.preventDefault();
    rows().find((row) => !row.hidden)?.querySelector('[data-first-action]')?.click();
  });
  search.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape' || !search.value) return;
    event.preventDefault();
    reset();
  });
  box.addEventListener('click', async (event) => {
    if (event.target.closest('[data-list-reset]')) return reset();
    const more = event.target.closest('[data-more]');
    if (!more) return;
    event.preventDefault();
    more.setAttribute('aria-busy', 'true');
    const now = turn;
    try {
      const fresh = (await read(more.href)).getElementById('ticket-transcripts');
      if (now !== turn) return;
      const added = [...fresh.querySelectorAll('[data-items] > *')];
      list().querySelector('[data-items]').append(...added);
      const next = fresh.querySelector('.tk-transcripts__more');
      more.parentElement.replaceWith(...(next ? [next] : []));
      shown(list());
      added[0]?.querySelector('a')?.focus({ preventScroll: true });
    } catch {
      more.removeAttribute('aria-busy');
      if (now === turn) openPage(more.href);
    }
  });
  apply();
}

addEventListener('keydown', (event) => {
  const isShortcut = (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'f';
  if (!isShortcut || !search?.isConnected || document.activeElement === search || document.querySelector('dialog[open]')) return;
  event.preventDefault();
  search.focus();
  search.select();
});

/* The reader. */
function dressReader(reader) {
  const looked = reader.querySelector('[data-reader-search]');
  if (!looked) return;
  const items = [...reader.querySelectorAll('.discord-conversation__item')];
  const count = reader.querySelector('[data-reader-count]');
  const none = reader.querySelector('[data-reader-none]');
  const conversation = reader.querySelector('.discord-conversation');
  const moreBox = reader.querySelector('.tk-reader__more');
  const more = moreBox.querySelector('[data-reader-more]');
  let room = PAGE_SIZE;

  function show() {
    const needle = looked.value.trim().toLowerCase();
    const found = items.filter((item) => !needle || item.dataset.searched.includes(needle));
    const kept = new Set(found.slice(0, room));
    let day;
    for (const item of items) {
      item.hidden = !kept.has(item);
      if (item.hidden) continue;
      // The day above the first message of each, among those shown.
      const separator = item.querySelector('.discord-conversation__day');
      if (separator) separator.hidden = item.dataset.day === day;
      day = item.dataset.day;
    }
    count.textContent = reader.dataset.count.replace('{count}', found.length);
    none.hidden = found.length > 0;
    none.textContent = reader.dataset.noMatch.replace('{query}', looked.value.trim());
    conversation.hidden = found.length === 0;
    const left = found.length - kept.size;
    moreBox.hidden = left <= 0;
    more.textContent = reader.dataset.showMore.replace('{count}', Math.min(PAGE_SIZE, left));
    paint(conversation, looked.value);
  }

  looked.addEventListener('input', () => {
    room = PAGE_SIZE;
    show();
  });
  more.addEventListener('click', () => {
    room += PAGE_SIZE;
    show();
  });
  show();
}

onPart('[data-transcripts]', dressList);
onPart('[data-reader]', dressReader);
onPage('[data-transcripts]', (_, signal) => {
  if (search?.value) search.focus({ preventScroll: true });
  signal.addEventListener('abort', () => {
    clearTimeout(timer);
    turn += 1;
    type = '';
    painted.clear();
    globalThis.CSS?.highlights?.delete(HIGHLIGHT);
  }, { once: true });
});
