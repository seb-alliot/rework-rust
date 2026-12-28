// The cases of the cell as a list, or in columns: kept by filter, search and
// tag, sorted, and counted again when one changes. The bin is read when it is opened.
import { notices } from 'kotbo/notices';
import { onPage, visitSignal } from 'kotbo/page';
import { readOrNull } from 'kotbo/read';

// Those of the page shown.
let list;
let rowsBox;
let bin;
let search;
let tagKept;
let sort;

const ACTIVE = ['OPEN', 'MONITORING'];
const URGENT = ['HIGH', 'CRITICAL'];
const SEVERITY_RANK = { CRITICAL: 3, HIGH: 2, NORMAL: 1, LOW: 0 };
const isActive = (row) => ACTIVE.includes(row.dataset.status);
const KEEPS = {
  triage: (row) => 'triage' in row.dataset,
  active: isActive,
  mine: (row) => isActive(row) && 'mine' in row.dataset,
  closed: (row) => !isActive(row),
  all: () => true,
};
const COUNTS = {
  active: isActive,
  urgent: (row) => isActive(row) && URGENT.includes(row.dataset.severity),
  review: (row) => 'reviewDue' in row.dataset,
  closed: (row) => !isActive(row),
};
const BIN = 'trash';
const VIEW = 'kotbo:wellbeing:view';
let filter;
let view;

export const cases = () => [...rowsBox.querySelectorAll('[data-case]')];
export const caseOf = (id) => cases().find((row) => row.dataset.case === id);
export const showsBin = () => filter === BIN;
export const showsBoard = () => view === 'board';

/** Without case nor accents, to compare. */
const fold = (text) => text.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
const said = (row) => fold(`${row.querySelector('.wb-case__title').textContent} ${row.querySelector('[data-subject-name]').textContent}`);

const byRecent = (a, b) => b.dataset.updated.localeCompare(a.dataset.updated);
const ORDERS = {
  recent: byRecent,
  severity: (a, b) => (SEVERITY_RANK[b.dataset.severity] ?? 0) - (SEVERITY_RANK[a.dataset.severity] ?? 0) || byRecent(a, b),
  // The cases without a day to look at them again come last.
  review: (a, b) => {
    const [first, second] = [a.dataset.review, b.dataset.review];
    if (!first || !second) return (first ? -1 : 0) + (second ? 1 : 0) || byRecent(a, b);
    return first.localeCompare(second);
  },
};

/** Whether the search and the tag keep the case. */
function isAsked(row) {
  const needle = fold(search.value.trim());
  const tag = tagKept?.value;
  return (!needle || said(row).includes(needle)) && (!tag || row.dataset.tags.split(' ').includes(tag));
}

/** The cases of the columns: whatever the filter of the list, the latest first. */
export const boardCases = () => cases().filter(isAsked).sort(byRecent);
/** The cases the page shows, in its order. */
export const shownCases = () => (showsBoard() ? boardCases() : cases().filter((row) => !row.parentElement.hidden));

/** What the search and the tag ask, for the columns which ask it too. */
export const asked = () => ({ needle: search.value, tag: tagKept?.value ?? '' });
export function ask(needle, tag) {
  search.value = needle;
  if (tagKept) tagKept.value = tag;
  draw();
}

/** The cases as a list or in columns, kept for the next visit. The bin is of the list only. */
export function showAs(wanted) {
  view = wanted === 'board' ? 'board' : 'list';
  if (showsBoard() && showsBin()) filter = 'active';
  try {
    localStorage.setItem(VIEW, view);
  } catch { /* Kept for this visit only. */ }
  draw();
}

function count() {
  const all = cases();
  for (const button of list.querySelectorAll('[data-filter]')) {
    const counted = button.querySelector('[data-count]');
    if (counted) counted.textContent = all.filter(KEEPS[button.dataset.filter]).length;
  }
  for (const figure of document.querySelectorAll('[data-counts]')) {
    figure.querySelector('.stat__value').textContent = all.filter(COUNTS[figure.dataset.counts]).length;
  }
  // The tab says how many are followed, and nothing when none is.
  const tab = document.getElementById('tab-cases');
  if (!tab) return;
  const active = all.filter(isActive).length;
  let counted = tab.querySelector('.tabs__count');
  if (active && !counted) counted = tab.appendChild(Object.assign(document.createElement('span'), { className: 'tabs__count' }));
  if (counted) {
    counted.textContent = active;
    counted.hidden = !active;
  }
}

/** Shows the list as its filter, its search, its tag and its order ask. */
export function draw() {
  for (const button of list.querySelectorAll('[data-filter]')) button.setAttribute('aria-pressed', String(button.dataset.filter === filter));
  bin.hidden = !showsBin();
  document.getElementById('wb-kept').hidden = showsBin();
  sort.hidden = showsBin();
  count();
  if (showsBin()) return;
  const all = cases();
  list.querySelector('[data-no-case]').hidden = all.length > 0;
  for (const row of all) row.parentElement.hidden = !(KEEPS[filter](row) && isAsked(row));
  rowsBox.append(...all.sort(ORDERS[sort.value]).map((row) => row.parentElement));
  list.querySelector('[data-none-kept]').hidden = !all.length || shownCases().length > 0;
  list.dispatchEvent(new CustomEvent('wb:drawn'));
}

/** The line of a case as the server just wrote it, in place of the one shown. */
export function redraw(id, fresh) {
  const row = caseOf(id);
  if (!row || !fresh) return;
  const current = row.getAttribute('aria-current');
  row.parentElement.replaceWith(fresh);
  if (current) caseOf(id)?.setAttribute('aria-current', current);
  draw();
}

/**
 * What a write changed of a case that isn't opened, from the case the bot
 * answered: reading it again would be written down as an opening. `badge`: the
 * one of its status.
 */
export function change(id, item, badge) {
  const row = caseOf(id);
  if (!row) return;
  const isFollowed = ACTIVE.includes(item.status);
  const today = new Date().toISOString().slice(0, 10);
  const isDue = isFollowed && Boolean(item.reviewAt) && item.reviewAt.slice(0, 10) <= today;
  Object.assign(row.dataset, { status: item.status, stage: item.stage ?? '', updated: item.updatedAt, review: item.reviewAt ?? '' });
  row.toggleAttribute('data-review-due', isDue);
  row.toggleAttribute('data-triage', isFollowed && item.source === 'DISCORD' && !item.assigneeId);
  row.querySelector('[data-status-badge]').replaceChildren(badge);
  const due = row.querySelector('.wb-mark--due');
  if (isDue && !due) row.querySelector('.wb-case__marks').append(list.querySelector('[data-due-mark]').content.cloneNode(true));
  else if (!isDue) due?.remove();
  draw();
}

export function remove(id) {
  caseOf(id)?.parentElement.remove();
  draw();
}

/** What the server answers for a part of the page, written by it. */
const part = async (name) => await readOrNull(`${location.pathname}?${new URLSearchParams({ part: name })}`, { as: 'part' })
  ?? new DocumentFragment();

/** The lines of the cases, and of the people, as they are now. Whether the server gave them. */
export async function refresh() {
  const signal = visitSignal();
  const fresh = await part('list');
  if (signal.aborted) return false;
  const rows = fresh.querySelector('[data-rows]');
  if (!rows) {
    notices.error(list.dataset.loadFailed);
    return false;
  }
  const opened = cases().find((row) => row.hasAttribute('aria-current'))?.dataset.case;
  rowsBox.replaceChildren(...rows.children);
  if (opened) caseOf(opened)?.setAttribute('aria-current', 'true');
  if (showsBin()) filter = 'active';
  draw();
  list.dispatchEvent(new CustomEvent('wb:list-read', { detail: { people: fresh.querySelector('[data-people]') } }));
  return true;
}

async function readBin() {
  const binned = bin.querySelector('[data-binned]');
  const signal = visitSignal();
  const fresh = await part('bin');
  if (signal.aborted) return;
  const isRead = fresh.childElementCount > 0 && !fresh.querySelector('[data-unread]');
  if (isRead) binned.replaceChildren(fresh);
  else notices.error(list.dataset.loadFailed);
}

onPage('#wb-list', (shown) => {
  list = shown;
  rowsBox = document.getElementById('wb-rows');
  bin = document.getElementById('wb-bin');
  [search, tagKept, sort] = ['[data-search]', '[data-tag-kept]', '[data-sort]'].map((field) => list.querySelector(field));
  filter = 'active';
  view = 'list';
  list.addEventListener('click', ({ target }) => {
    const picked = target.closest('[data-filter]');
    if (!picked) return;
    filter = picked.dataset.filter;
    draw();
    if (showsBin()) readBin();
  });
  search.addEventListener('input', draw);
  tagKept?.addEventListener('change', draw);
  sort.addEventListener('change', draw);
  draw();
});
