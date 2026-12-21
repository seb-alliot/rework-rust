// The entrants of a tournament: their order, the names pasted, and the dialogs
// that change one of them.
import { send } from 'kotbo/send';

const LONGEST_NAME = 64;

// ── Their order ──
const list = document.querySelector('[data-order]');
/** The writes follow one another: the bot keeps the last order. */
let writing = Promise.resolve();

function saveOrder() {
  const rows = [...list.children];
  rows.forEach((row, index) => {
    row.querySelector('.tournament-rows__rank').textContent = index + 1;
    row.querySelector('[data-shifts="-1"]').disabled = index === 0;
    row.querySelector('[data-shifts="1"]').disabled = index === rows.length - 1;
  });
  const entrantIds = rows.map((row) => row.dataset.id);
  writing = writing.then(() => send('PUT', list.dataset.order, { entrantIds })).catch(({ reason }) => {
    alert(typeof reason === 'string' ? reason : document.body.dataset.saveFailed);
    location.reload();
  });
}

function shift(row, to) {
  const rows = [...list.children];
  const from = rows.indexOf(row);
  if (to === from || !rows[to]) return;
  if (to < from) rows[to].before(row);
  else rows[to].after(row);
  saveOrder();
}

list?.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-shifts]');
  if (!button) return;
  const row = button.closest('li');
  shift(row, [...list.children].indexOf(row) + Number(button.dataset.shifts));
  // At an end of the list, the arrow used is off.
  (button.disabled ? row.querySelector('[data-shifts]:enabled') : button)?.focus();
});

let dragged = null;
const mark = (row) => {
  list.querySelector('.is-target')?.classList.remove('is-target');
  if (row && row !== dragged) row.classList.add('is-target');
};
list?.addEventListener('dragstart', (event) => {
  dragged = event.target.closest('li');
  dragged.classList.add('is-dragged');
  event.dataTransfer.effectAllowed = 'move';
  event.dataTransfer.setData('text/plain', dragged.dataset.name);
  event.dataTransfer.setDragImage(dragged, 0, 0);
});
list?.addEventListener('dragover', (event) => {
  const row = event.target.closest('li');
  if (!dragged || !row) return;
  event.preventDefault();
  mark(row);
});
list?.addEventListener('drop', (event) => {
  const row = event.target.closest('li');
  if (!dragged || !row) return;
  event.preventDefault();
  shift(dragged, [...list.children].indexOf(row));
});
list?.addEventListener('dragend', () => {
  mark(null);
  dragged?.classList.remove('is-dragged');
  dragged = null;
});

// ── The names pasted ──
const paste = document.querySelector('form[data-pastes]');
paste?.querySelector('textarea').addEventListener('input', ({ target }) => {
  const known = [...document.querySelectorAll('li[data-name]')].map((row) => row.dataset.name.toLowerCase());
  const seen = new Set(known);
  const names = [];
  let duplicates = 0;
  for (const line of target.value.split('\n')) {
    const name = line.trim().slice(0, LONGEST_NAME);
    if (!name) continue;
    if (seen.has(name.toLowerCase())) duplicates += 1;
    else {
      seen.add(name.toLowerCase());
      names.push(name);
    }
  }
  paste.elements.names.value = JSON.stringify(names);
  const note = paste.querySelector('[data-duplicates]');
  note.hidden = !duplicates;
  note.textContent = note.dataset.duplicates.replace('{count}', duplicates);
  const submit = paste.querySelector('[data-says-count]');
  submit.disabled = !names.length;
  submit.textContent = submit.dataset.saysCount.replace('{count}', names.length);
});

// ── The dialogs ──
/** Before `modal.js` opens it: the dialog is about the row of its button. */
document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-sent-to]');
  if (!button) return;
  const dialog = document.getElementById(button.dataset.opens);
  const form = dialog.querySelector('form');
  form.dataset.writes = button.dataset.sentTo;
  dialog.querySelector('.modal__title').textContent = button.getAttribute('aria-label');
  dialog.querySelector('[data-member-search]')?.dispatchEvent(new Event('kotbo:clear'));
  const { name } = form.elements;
  if (name?.matches?.('input')) name.value = name.defaultValue = button.closest('li').dataset.name;
}, { capture: true });

const edit = document.querySelector('#edit-entrant form');
/** A replacement brings its own name. */
edit?.addEventListener('change', ({ target }) => {
  if (target.name === 'userId') edit.elements.name.disabled = Boolean(target.value);
});
edit?.addEventListener('submit', (event) => {
  const { name, userId } = edit.elements;
  if (userId?.value || name.value.trim() !== name.defaultValue) return;
  event.preventDefault();
  event.stopPropagation();
  edit.closest('dialog').close();
});
