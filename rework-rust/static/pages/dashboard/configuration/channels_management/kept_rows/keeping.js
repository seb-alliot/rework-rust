// Keeps a row of `kept_rows.js`: one at a time, without drawing it again.
import { markSaved } from 'kotbo/actions';
import { notices } from 'kotbo/notices';
import { ROW, asItIs, formOf, isWaiting, kept, own, showWaiting } from './rows.js';

// Sends for them all: a form that sent itself would turn its buttons off meanwhile.
const sender = Object.assign(document.createElement('span'), { hidden: true });
sender.dataset.asksBot = '';
document.body.append(sender);
let answered = null;
sender.addEventListener('htmx:afterRequest', ({ detail }) => { answered = detail; });

/** The answer, or `null` when it is refused: `swapped_forms.js` then says why. */
async function post(address, form, isAsked) {
  answered = null;
  if (isAsked) sender.dataset.saved = form.dataset.saved;
  else delete sender.dataset.saved;
  try {
    await window.htmx.ajax('POST', address, { source: sender, target: sender, swap: 'none', values: new FormData(form) });
  } catch {
    return null;
  }
  return answered?.successful ? answered.xhr.responseText : null;
}

/** The key of the row the server has before `row`, which it doesn't have. */
function rowBefore(row) {
  let before = row.previousElementSibling;
  while (before && !(before.matches(ROW) && kept.has(formOf(before)))) before = before.previousElementSibling;
  return before ? formOf(before).getAttribute('action').split('/').at(-1) : '-';
}

/** The list of `row` is no longer the one its parent was saved with. */
function markChanged(row) {
  if (row.closest('[data-in-draft]')) return;
  row.closest('[data-rows]').dataset.rowsChanged = '';
}

// Nothing moves under a click that has begun. The list of a select, or the edge of the
// window, may keep its end for themselves: it isn't waited for long.
const LONGEST_PRESS = 500;
let isPressed = false;
addEventListener('pointerdown', () => { isPressed = true; }, true);
for (const type of ['pointerup', 'pointercancel']) addEventListener(type, () => { isPressed = false; }, true);
async function released() {
  if (!isPressed) return;
  await new Promise((resolve) => {
    for (const type of ['pointerup', 'pointercancel']) addEventListener(type, resolve, { once: true });
    setTimeout(resolve, LONGEST_PRESS);
  });
  // The click comes after.
  await new Promise((resolve) => { setTimeout(resolve); });
}

export function showRefusal(row, refusal) {
  own(row, '[data-row-refusal]').forEach((old) => old.remove());
  if (!refusal) return;
  if (refusal.nextElementSibling) row.lastElementChild.before(refusal);
  else row.append(refusal);
}

// Set by `repeated_rows.js`, from the place of the row.
const FROM_ITS_PLACE = ['aria-label', 'disabled'];

/** Takes the address of `fresh`, the same row drawn by the server, and its buttons. */
function follow(row, fresh) {
  for (const name of ['action', 'hx-post']) row.setAttribute(name, fresh.getAttribute(name));
  const drawn = own(fresh, '[data-changes-row]');
  const buttons = own(row, '[data-changes-row]');
  // The last one removes the row. One that was just added had it alone.
  if (drawn.length > buttons.length) buttons.at(-1).before(...drawn.slice(0, -1));
  own(row, '[data-changes-row]').forEach((button, at) => {
    if (button === drawn[at]) return;
    for (const { name } of [...button.attributes]) if (!drawn[at].hasAttribute(name) && !FROM_ITS_PLACE.includes(name)) button.removeAttribute(name);
    for (const { name, value } of drawn[at].attributes) button.setAttribute(name, value);
  });
  window.htmx.process(row);
  // Numbered again, with the arrows of the first and of the last turned off.
  row.dispatchEvent(new Event('kotbo:replaced', { bubbles: true }));
}

/** Whether the server then has the row as it is. */
async function keep(row, isAsked) {
  const form = formOf(row);
  if (!row.isConnected) return true;
  if (!isWaiting(row)) {
    // Written back as it was, after a refusal.
    showRefusal(row, null);
    markSaved(form);
    if (isAsked) notices.success(form.dataset.saved);
    return true;
  }
  const sent = asItIs(form);
  const address = form.getAttribute('action');
  const place = kept.has(form) ? '' : `?after=${encodeURIComponent(rowBefore(row))}`;
  const answer = await post(`${address}${isAsked ? '' : '/keep'}${place}`, form, isAsked);
  if (answer === null) return false;
  await released();
  if (!row.isConnected) return true;
  const fresh = answer ? new DOMParser().parseFromString(answer, 'text/html').querySelector(ROW) : null;
  const refusal = fresh && own(fresh, '[data-row-refusal]')[0];
  showRefusal(row, refusal);
  if (refusal) return false;
  kept.set(form, sent);
  markChanged(row);
  if (fresh?.matches('form')) follow(row, fresh);
  // More may have been written meanwhile.
  if (!isWaiting(row)) markSaved(form);
  return true;
}

// One at a time: what a row becomes changes where the next change of it goes.
let last = Promise.resolve();
let count = 0;
export function queue(row, isAsked = false) {
  count += 1;
  const done = last.then(() => keep(row, isAsked)).catch((error) => {
    console.error(error);
    return false;
  }).finally(() => {
    count -= 1;
    showWaiting();
  });
  last = done;
  return done;
}
/** Whether a row is being kept. */
export const isKeeping = () => count > 0;
export async function idle() {
  while (count) await last;
}
