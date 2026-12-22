// The drops that fell: who claimed each one, read when its row is opened, and
// the way back to the latest ones once older ones were added.
const PART = 'drops-history';
const partNow = () => document.getElementById(PART);
/** The drop whose winners are shown, kept through a part drawn again. */
let opened = null;
/** The latest drops, as the page first showed them. */
let latest;

function remember() {
  const part = partNow();
  latest = { count: part.querySelectorAll('[data-drop]').length, more: part.querySelector('[data-more]')?.cloneNode(true) };
}

const rowOf = (id) => [...partNow().querySelectorAll('[data-drop]')].find((row) => row.dataset.drop === id);
const winnersOf = (id) => document.getElementById(`drop-winners-${id}`);

function close(id) {
  winnersOf(id)?.remove();
  rowOf(id)?.querySelector('[data-shows-winners]')?.setAttribute('aria-expanded', 'false');
  if (opened === id) opened = null;
}

async function open(id) {
  if (opened) close(opened);
  const row = rowOf(id);
  if (!row) return;
  opened = id;
  row.querySelector('[data-shows-winners]').setAttribute('aria-expanded', 'true');
  const winners = document.createElement('tr');
  winners.id = `drop-winners-${id}`;
  winners.className = 'drops-table__winners';
  const cell = winners.insertCell();
  cell.colSpan = row.cells.length;
  cell.setAttribute('aria-busy', 'true');
  row.after(winners);
  let found;
  try {
    const response = await fetch(`${location.pathname}?${new URLSearchParams({ winners: id, part: 1 })}`);
    found = response.ok && await response.text();
  } catch { /* Said below. */ }
  if (!winners.isConnected) return;
  cell.removeAttribute('aria-busy');
  // Written by the page's own server.
  if (found) cell.innerHTML = found;
  else cell.append(Object.assign(document.createElement('p'), { className: 'drops-warning', textContent: row.parentElement.dataset.failed }));
}

function showLatest() {
  const part = partNow();
  const rows = [...part.querySelectorAll('[data-drop]')];
  for (const row of rows.slice(latest.count)) {
    if (row.dataset.drop === opened) close(opened);
    row.remove();
  }
  const more = part.querySelector('[data-more]');
  const first = latest.more?.cloneNode(true);
  if (more && first) more.replaceWith(first);
  else if (more) more.remove();
  else if (first) part.querySelector('[data-shows-latest]').before(first);
}

/** The way back is offered once older drops were added. */
function follow() {
  const part = partNow();
  const button = part.querySelector('[data-shows-latest]');
  const show = () => { button.hidden = part.querySelectorAll('[data-drop]').length <= latest.count; };
  const rows = part.querySelector('[data-items]');
  if (rows) new MutationObserver(show).observe(rows, { childList: true });
  show();
}

document.addEventListener('click', ({ target }) => {
  const toggle = target.closest('[data-shows-winners]');
  if (toggle) {
    const { drop } = toggle.closest('[data-drop]').dataset;
    if (opened === drop) close(drop);
    else open(drop);
  } else if (target.closest('[data-shows-latest]')) showLatest();
});

// Another filter, or a drop that just fell: the part was drawn again.
document.addEventListener('kotbo:replaced', ({ target }) => {
  if (target.id !== PART) return;
  const shown = opened;
  opened = null;
  remember();
  follow();
  // A drop still open may have been claimed again since.
  if (shown) open(shown);
});

remember();
follow();
