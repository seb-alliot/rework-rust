// The window of a kind of ticket: its tabs, its new lines, and the way back when it is
// cancelled.
import { fieldsOf, form, kindRows, kinds, questionsOf } from './shown.js';

/** Sets a field as a member would, so that what shows it follows. */
export function put(field, wanted) {
  if (field.type === 'select-multiple') for (const option of field.options) option.selected = wanted.includes(option.value);
  else if (field.type === 'checkbox') field.checked = wanted;
  else field.value = wanted;
  field.dispatchEvent(new Event('change', { bubbles: true }));
}

function read(field) {
  if (field.type === 'select-multiple') return [...field.selectedOptions].map((option) => option.value);
  return field.type === 'checkbox' ? field.checked : field.value;
}

/** Opens the editor of `row` on its first tab. */
function openEditor(row) {
  const dialog = row.querySelector('dialog');
  showTab(dialog, 'general');
  dialog.showModal();
}

export function showTab(dialog, tab) {
  for (const radio of dialog.querySelectorAll('.segmented__input')) radio.checked = radio.value === tab;
  for (const pane of dialog.querySelectorAll('[data-pane]')) pane.hidden = pane.dataset.pane !== tab;
}

// A kind made for the occasion: cancelling forgets it.
const fresh = new WeakSet();
const snapshots = new WeakMap();
let isQuiet = false;

export function addKind({ quiet }) {
  isQuiet = quiet;
  kinds.querySelector(':scope > li > [data-adds]').click();
}

/** Never without a kind: the panel needs one button. */
export function keepOne() {
  if (!kindRows().length) addKind({ quiet: true });
}

/** A line the server drew: it is an edit, and what it needs first is at hand. */
export function welcomeLine(line) {
  if (line.hasAttribute('data-new')) {
    line.removeAttribute('data-new');
    if (!isQuiet) {
      fresh.add(line);
      openEditor(line);
    }
    isQuiet = false;
  } else if (line.matches('.tkc-question, .tkc-profile')) {
    line.querySelector('input:not([type="hidden"])').focus();
  }
  form.dispatchEvent(new Event('input', { bubbles: true }));
}

/** `cloneNode` forgets what is picked in the lists. */
function copied(question) {
  const copy = question.cloneNode(true);
  const lists = question.querySelectorAll('select');
  copy.querySelectorAll('select').forEach((select, at) => { select.value = lists[at].value; });
  return copy;
}

function snapshot(row) {
  return {
    values: fieldsOf(row).map((field) => [field, read(field)]),
    questions: questionsOf(row).map(copied),
  };
}

function restore(row, { values, questions }) {
  for (const [field, wanted] of values) put(field, wanted);
  row.querySelector('.tkc-question-list').replaceChildren(...questions);
  row.dispatchEvent(new Event('kotbo:filled', { bubbles: true }));
  form.dispatchEvent(new Event('input', { bubbles: true }));
}

export function pressInKinds(event) {
  const row = event.target.closest('[data-kind]');
  if (!row) return;
  const opener = event.target.closest('[data-opens]');
  if (opener && opener.closest('dialog') === null) {
    // `modal.js` opens it; here, only from its first tab and with a way back.
    showTab(row.querySelector('dialog'), 'general');
    if (!fresh.has(row)) snapshots.set(row, snapshot(row));
  } else if (event.target.closest('[data-cancels-kind]')) {
    const dialog = row.querySelector('dialog');
    if (fresh.has(row)) {
      row.remove();
      keepOne();
      kinds.dispatchEvent(new Event('input', { bubbles: true }));
    } else if (snapshots.has(row)) {
      restore(row, snapshots.get(row));
    }
    dialog.close();
  }
}
// Closed by its cross, Escape or « Done »: its edits wait for the page to be saved.
document.addEventListener('close', ({ target }) => {
  const row = target.closest?.('[data-kind]');
  if (row) fresh.delete(row);
}, true);
