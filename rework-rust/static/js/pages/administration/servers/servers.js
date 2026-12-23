// `/admin/servers` (`pages/administration/servers.html`): the list searched,
// filtered and sorted, and the server opened beside it, which `?open=` names.
import { show } from 'kotbo/live-parts';

const list = document.querySelector('[data-server-list]');
const field = document.getElementById('server-search');
const clear = list.querySelector('[data-clears]');
const count = list.querySelector('.server-tools__count');
const drawer = document.getElementById('server-drawer');
const names = new Intl.Collator(document.documentElement.lang, { sensitivity: 'base' });
const written = new Intl.NumberFormat(document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB');

const WORDS = new Set(['name', 'plan']);
let sorted = { by: 'members', isDown: true };
let state = '';

const isIn = (row, wanted) => !wanted || wanted in row.dataset;

function compare({ dataset: one }, { dataset: other }) {
  const { by, isDown } = sorted;
  const order = WORDS.has(by) ? names.compare(one[by], other[by]) : one[by] - other[by];
  return isDown ? -order : order;
}

function draw() {
  const body = document.getElementById('server-rows');
  const rows = [...body.rows].sort(compare);
  const asked = field.value.trim().toLowerCase();
  let shown = 0;
  for (const row of rows) {
    const { id, name, plan } = row.dataset;
    row.hidden = !isIn(row, state) || !(id.includes(asked) || name.toLowerCase().includes(asked) || plan.toLowerCase().includes(asked));
    shown += !row.hidden;
  }
  body.append(...rows);
  clear.hidden = !field.value;
  count.textContent = (shown === 1 ? count.dataset.one : count.dataset.many).replace('{n}', written.format(shown));
  list.querySelector('[data-no-server]').hidden = shown > 0;
  for (const button of list.querySelectorAll('[data-state]')) {
    button.querySelector('.filters__count').textContent = written.format(rows.filter((row) => isIn(row, button.dataset.state)).length);
    if (button.dataset.state === state) button.setAttribute('aria-current', 'true');
    else button.removeAttribute('aria-current');
  }
}

/** The drawer holds what the server put in it. */
function openOrClose() {
  const isFilled = Boolean(document.getElementById('server-panel').firstElementChild);
  if (isFilled && !drawer.open) drawer.showModal();
  else if (!isFilled && drawer.open) drawer.close();
}

field.addEventListener('input', draw);
clear.addEventListener('click', () => {
  field.value = '';
  field.focus();
  draw();
});

list.addEventListener('click', ({ target }) => {
  const filter = target.closest('[data-state]');
  const sorts = target.closest('[data-sorts]');
  if (filter) state = filter.dataset.state;
  else if (sorts) {
    const by = sorts.dataset.sorts;
    sorted = { by, isDown: sorted.by === by && !sorted.isDown };
    for (const heading of list.querySelectorAll('th[aria-sort]')) heading.removeAttribute('aria-sort');
    sorts.closest('th').setAttribute('aria-sort', sorted.isDown ? 'descending' : 'ascending');
  } else return;
  draw();
});

document.addEventListener('keydown', (event) => {
  if (event.key !== '/' || event.ctrlKey || event.metaKey || event.altKey || drawer.open) return;
  if (event.target.matches('input, textarea, [contenteditable]')) return;
  event.preventDefault();
  field.focus();
});

document.addEventListener('kotbo:replaced', ({ target }) => {
  if (target.id === 'server-rows') draw();
  if (target.id === 'server-panel') openOrClose();
});

drawer.addEventListener('close', () => {
  const address = new URL(location.href);
  if (!address.searchParams.has('open')) return;
  address.searchParams.delete('open');
  history.replaceState(null, '', address);
  // A new one, for the same server to be opened again.
  const panel = document.getElementById('server-panel');
  panel.replaceWith(panel.cloneNode(false));
  // Drops what is being read for the server just closed: it would open again.
  show(location.href, { isAsked: false });
});

draw();
openOrClose();
