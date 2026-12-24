// The entries of `components/transcripts/entries.html`: searched without accents or case,
// filtered by type, and picked as in a file explorer. What is written is sent with the
// entries picked; the part comes back whole, and finds again here what was picked, looked
// for and scrolled to. Works without htmx too, on the public page.
//   `transcript:anchor`  `{id, summary}`, the entry a copy is made around, or none
import { writeDates } from 'kotbo/dates';

const PAGE_SIZE = 150;
const HIGHLIGHT = 'transcript-hit';
let state;

const strip = (written) => written.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
const termsOf = (query) => strip(query).split(/\s+/).filter(Boolean);

const partNow = () => document.querySelector('[data-transcript-entries]');
const rowsOf = (part) => [...part.querySelectorAll('[data-entry]')];
const idOf = (row) => row.dataset.entry;
const isGone = (row) => row.classList.contains('is-gone');

const searched = new WeakMap();
function textOf(row) {
  if (!searched.has(row)) searched.set(row, strip(row.dataset.searched));
  return searched.get(row);
}

function foundIn(part) {
  const terms = termsOf(state.query);
  return rowsOf(part).filter((row) => (!state.types.size || state.types.has(row.dataset.type)) && terms.every((term) => textOf(row).includes(term)));
}

/* The words looked for, painted without touching the text. */
function rangesIn(node, terms) {
  let plain = '';
  const origin = [];
  for (let at = 0; at < node.data.length; at += 1) {
    for (const letter of strip(node.data[at])) {
      plain += letter;
      origin.push(at);
    }
  }
  const ranges = [];
  for (const term of terms) {
    for (let at = plain.indexOf(term); at >= 0; at = plain.indexOf(term, at + 1)) {
      const range = document.createRange();
      range.setStart(node, origin[at]);
      range.setEnd(node, origin[at + term.length - 1] + 1);
      ranges.push(range);
    }
  }
  return ranges;
}

function paint(rows) {
  if (!globalThis.CSS?.highlights) return;
  const terms = termsOf(state.query);
  const ranges = [];
  for (const row of terms.length ? rows : []) {
    for (const text of row.querySelectorAll('.transcript-entry__summary b, [data-field]')) {
      if (text.firstChild) ranges.push(...rangesIn(text.firstChild, terms));
    }
  }
  if (ranges.length) CSS.highlights.set(HIGHLIGHT, new Highlight(...ranges));
  else CSS.highlights.delete(HIGHLIGHT);
}

/* What is picked: `state.picked` also keeps those a filter hides, which don't count. */
const pickedOf = (found) => found.filter((row) => state.picked.has(idOf(row)));

function range(ids, from, to) {
  const start = ids.indexOf(from);
  const end = ids.indexOf(to);
  if (end < 0) return [];
  if (start < 0) return [to];
  return ids.slice(Math.min(start, end), Math.max(start, end) + 1);
}

function toggle(id) {
  if (!state.picked.delete(id)) state.picked.add(id);
}

function click(ids, id, { ctrlKey, metaKey, shiftKey }) {
  const adds = ctrlKey || metaKey;
  if (shiftKey) {
    const span = range(ids, state.start ?? id, id);
    state.picked = new Set(adds ? [...state.picked, ...span] : span);
    state.start ??= id;
  } else {
    if (adds) toggle(id);
    else state.picked = new Set([id]);
    state.start = id;
  }
  state.current = id;
}

function pickAll(ids) {
  state.picked = new Set(ids);
  state.start = ids[0] ?? null;
  state.current = ids.at(-1) ?? null;
}

function pickNone() {
  state.picked = new Set();
  state.start = null;
}

function move(ids, event) {
  if (!ids.length) return;
  const adds = event.ctrlKey || event.metaKey;
  const at = ids.indexOf(state.current);
  const next = { Home: 0, End: ids.length - 1, ArrowDown: Math.min(ids.length - 1, at + 1), ArrowUp: Math.max(0, at - 1) }[event.key];
  const id = ids[next];
  state.current = id;
  // With Ctrl alone, only the current line moves.
  if (adds && !event.shiftKey) return;
  if (event.shiftKey) {
    if (!ids.includes(state.start)) state.start = ids[at] ?? id;
    const span = range(ids, state.start, id);
    state.picked = new Set(adds ? [...state.picked, ...span] : span);
  } else {
    state.picked = new Set([id]);
    state.start = id;
  }
}

/** Whether the key was one of the list. */
function press(part, ids, event) {
  const adds = event.ctrlKey || event.metaKey;
  if (['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) move(ids, event);
  else if (event.key === ' ' && adds && state.current) {
    toggle(state.current);
    state.start = state.current;
  } else if (event.key.toLowerCase() === 'a' && adds) pickAll(ids);
  else if (event.key === 'Escape' && state.picked.size) pickNone();
  else if (event.key === 'Delete') {
    const button = part.querySelector(':is([data-removes-picked], [data-restores-picked]):not([hidden], :disabled)');
    if (!button) return false;
    button.click();
  } else return false;
  return true;
}

/* What the part shows of all this. */
function showTools(part, found) {
  const picked = pickedOf(found);
  const said = part.querySelector('[data-picked-count]');
  said.textContent = picked.length === 1 ? said.dataset.pickedOne : said.dataset.pickedCount.replace('{count}', picked.length);
  part.querySelector('[data-picks-all]').disabled = !found.length;
  part.querySelector('[data-picks-none]').disabled = !picked.length;
  const removes = part.querySelector('[data-removes-picked]');
  if (!removes) return;
  const restores = part.querySelector('[data-restores-picked]');
  const areGone = picked.length > 0 && picked.every(isGone);
  removes.hidden = areGone;
  removes.disabled = !picked.length;
  restores.hidden = !areGone;
  part.querySelector('[data-masks-picked]').disabled = !picked.length;
  part.querySelector('[data-renames-picked]').disabled = !picked.some((row) => row.dataset.hasMembers !== undefined);
  part.querySelector('[data-anchors]').disabled = picked.length !== 1 || idOf(picked[0]) === state.anchor;
  for (const button of part.querySelectorAll('#transcript-masks button')) {
    const holders = picked.flatMap((row) => [...row.querySelectorAll('[data-field]')].filter((held) => held.dataset.field === button.value));
    const areMasked = holders.every((held) => held.dataset.isMasked !== undefined);
    const isShown = holders.length > 0 && areMasked === (button.dataset.unmasks !== undefined);
    button.hidden = !isShown;
    button.classList.toggle('menu__item', isShown);
  }
  part.querySelector('[data-picked]').replaceChildren(...picked.map((row) => {
    const sent = document.createElement('input');
    sent.type = 'hidden';
    sent.name = 'entries';
    sent.value = idOf(row);
    return sent;
  }));
}

function show(part) {
  const rows = rowsOf(part);
  const found = foundIn(part);
  const shown = new Set(found.slice(0, state.room));
  const list = part.querySelector('[role="listbox"]');
  for (const row of rows) {
    const id = idOf(row);
    row.hidden = !shown.has(row);
    row.setAttribute('aria-selected', state.picked.has(id));
    row.classList.toggle('is-current', state.current === id);
    row.classList.toggle('is-anchor', state.anchor === id);
    row.querySelector('[data-anchor-badge]').hidden = state.anchor !== id;
  }
  list.hidden = !found.length;
  part.querySelector('[data-none]').hidden = found.length > 0;
  const current = rows.find((row) => idOf(row) === state.current);
  if (current) list.setAttribute('aria-activedescendant', current.id);
  else list.removeAttribute('aria-activedescendant');
  const count = part.querySelector('[data-count]');
  count.textContent = count.dataset.count.replace('{shown}', found.length).replace('{total}', rows.length);
  const more = part.querySelector('[data-more]');
  const left = found.length - shown.size;
  more.hidden = left <= 0;
  more.firstElementChild.textContent = more.firstElementChild.dataset.label.replace('{count}', Math.min(PAGE_SIZE, left));
  showTools(part, found);
  paint(shown);
}

function filter(part) {
  state.room = PAGE_SIZE;
  show(part);
  part.querySelector('[data-scroller]').scrollTop = 0;
}

function dress(part, isSame) {
  if (!isSame || !state) state = { query: '', types: new Set(), picked: new Set(), start: null, current: null, anchor: null, room: PAGE_SIZE, top: 0 };
  writeDates(part);
  part.querySelector('[data-searches]').value = state.query;
  for (const type of part.querySelectorAll('[data-type-filter]')) type.checked = state.types.has(type.value);
  show(part);
  const scroller = part.querySelector('[data-scroller]');
  scroller.scrollTop = state.top;
  scroller.addEventListener('scroll', () => { state.top = scroller.scrollTop; }, { passive: true });
}

document.addEventListener('input', ({ target }) => {
  if (!target.matches('[data-transcript-entries] [data-searches]')) return;
  state.query = target.value;
  filter(partNow());
});
document.addEventListener('change', ({ target }) => {
  if (!target.matches('[data-transcript-entries] [data-type-filter]')) return;
  if (target.checked) state.types.add(target.value);
  else state.types.delete(target.value);
  filter(partNow());
});

document.addEventListener('click', (event) => {
  const { target } = event;
  const part = target.closest('[data-transcript-entries]');
  if (!part) return;
  const ids = foundIn(part).map(idOf);
  const row = target.closest('[data-entry]');
  if (target.closest('[data-picks-all]')) pickAll(ids);
  else if (target.closest('[data-picks-none]')) pickNone();
  else if (target.closest('[data-more] button')) state.room += PAGE_SIZE;
  else if (target.closest('[data-anchors]')) {
    const anchor = pickedOf(foundIn(part))[0];
    const detail = { id: idOf(anchor), summary: anchor.querySelector('.transcript-entry__summary [data-field]').textContent };
    part.dispatchEvent(new CustomEvent('transcript:anchor', { bubbles: true, detail }));
    return;
  } else if (row) {
    // Neither the sheet of a role nor a text dragged over to be copied picks the row.
    if (target.closest('a') || getSelection().toString()) return;
    click(ids, idOf(row), event);
  } else if (target.closest('[data-scroller]')) pickNone();
  else return;
  show(part);
});

document.addEventListener('keydown', (event) => {
  const part = event.target.matches('[data-transcript-entries] [role="listbox"]') && event.target.closest('[data-transcript-entries]');
  if (!part) return;
  const ids = foundIn(part).map(idOf);
  if (!press(part, ids, event)) return;
  event.preventDefault();
  if (event.key === 'Delete') return;
  state.room = Math.max(state.room, ids.indexOf(state.current) + 1);
  show(part);
  part.querySelector('.transcript-entry.is-current')?.scrollIntoView({ block: 'nearest' });
});

document.addEventListener('transcript:anchor', ({ detail }) => {
  state.anchor = detail?.id ?? null;
  show(partNow());
});

document.addEventListener('kotbo:added', ({ target }) => {
  const isPart = target.matches('[data-transcript-entries]');
  const part = isPart ? target : target.querySelector('[data-transcript-entries]');
  if (part) dress(part, isPart);
});
const first = partNow();
if (first) dress(first, false);
