// The rows of the threads: naming rules, buttons of a panel and their questions. Each is
// saved by itself once one of its fields is changed, without being drawn again; its
// button does the same at once. Only the Escape key gives up what was written since.
//   <… data-row data-keeps-row>  a row, which is a form or names its own (`data-part-of`)
//   `data-unkept`                it was added here: the server doesn't have it yet
//   `data-in-draft`              it is kept, but its button puts it in what is saved
//   <button data-changes-row>    moves or removes it, at an address its content may change
//   <p data-row-refusal>         why it wasn't kept
//   <form data-takes-rows>       sent once all the rows of its part are kept
//   <… data-rows data-rows-changed>  its rows aren't those what holds it was last saved
//                                with: the journal and the message on Discord wait for it
// The server answers `POST {address}/keep` with nothing, or with the row to read what
// changed in it (`rows/mod.rs`). `?after=` tells it where a new one is.
import { bodyOf, markSaved, markUnsaved, showEdits } from 'kotbo/actions';
import { notices } from 'kotbo/notices';

const PAGE = '#channels-management';
const ROW = '[data-keeps-row]';

const formOf = (row) => (row.matches('form') ? row : document.getElementById(row.dataset.partOf));
const rowsOf = (within) => [...(within.matches?.(ROW) ? [within] : []), ...within.querySelectorAll(ROW)];
// A button holds the rows of its questions.
const own = (row, wanted) => [...row.querySelectorAll(wanted)].filter((one) => one.closest(ROW) === row);
const partOf = (form) => [...document.querySelectorAll('[data-part-of]')].find(({ dataset }) => dataset.partOf === form.id);

// --- What the server has of each row

/** What each form held when it was last kept; nothing for one that never was. */
const kept = new WeakMap();
const known = new WeakSet();

const contentOf = (form) => JSON.stringify(bodyOf(form));
const isTicked = (field) => ['checkbox', 'radio'].includes(field.type);
const valueOf = (field) => (isTicked(field) ? field.checked
  : field.type === 'select-multiple' ? JSON.stringify([...field.selectedOptions].map(({ value }) => value)) : field.value);
const fieldsOf = (form) => [...form.elements].filter(({ name, type }) => name && type !== 'hidden' && type !== 'submit');
const asItIs = (form) => ({ content: contentOf(form), values: new Map(fieldsOf(form).map((field) => [field, valueOf(field)])) });

const isWaiting = (row) => kept.get(formOf(row))?.content !== contentOf(formOf(row));

/** What a form takes is saved with it: its button is on while a row waits, or was
 * changed since. */
function showWaiting() {
  for (const form of document.querySelectorAll('form[data-takes-rows]')) {
    const part = partOf(form);
    const waits = rowsOf(part).some((row) => row.dataset.inDraft !== undefined || isWaiting(row));
    form.toggleAttribute('data-has-rows', waits || Boolean(part.querySelector('[data-rows-changed]')));
    showEdits(form);
  }
}

function begin() {
  for (const row of rowsOf(document)) {
    const form = formOf(row);
    if (known.has(form)) continue;
    known.add(form);
    if (row.dataset.unkept === undefined) kept.set(form, asItIs(form));
    else markUnsaved(form);
  }
  showWaiting();
}

// --- Keeping a row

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

function showRefusal(row, refusal) {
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
function queue(row, isAsked = false) {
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
async function idle() {
  while (count) await last;
}

let isRestoring = false;
document.addEventListener('change', ({ target }) => {
  const row = target.closest?.(ROW);
  if (row && !isRestoring) queue(row);
});
document.addEventListener('input', showWaiting);

// --- Giving up

function put(field, value) {
  if (isTicked(field)) field.checked = value;
  else if (field.type === 'select-multiple') {
    const picked = JSON.parse(value);
    for (const option of field.options) option.selected = picked.includes(option.value);
  } else field.value = value;
}

function restore(form, { values }) {
  isRestoring = true;
  // In their order: the first ones change what the next ones offer.
  for (const [field, value] of values) {
    if (valueOf(field) === value || (field.type === 'radio' && !value)) continue;
    put(field, value);
    field.dispatchEvent(new Event('change', { bubbles: true }));
  }
  isRestoring = false;
}

// Before the lists of a search, which close first.
document.addEventListener('keydown', async ({ key, target, isComposing }) => {
  const row = key === 'Escape' && !isComposing && target.closest?.(ROW);
  if (!row || target.getAttribute('aria-expanded') === 'true') return;
  await idle();
  if (!row.isConnected) return;
  const form = formOf(row);
  if (!kept.has(form)) {
    own(row, '[data-removes]')[0]?.click();
    return;
  }
  restore(form, kept.get(form));
  showRefusal(row, null);
  markSaved(form);
  showWaiting();
}, true);

// --- What else is sent waits for the rows

/** Keeps those of `part`, and gives the first one that couldn't be. */
async function takeAll(part) {
  let refused = null;
  for (const row of rowsOf(part)) {
    if (!await queue(row)) {
      // Not used as the form is: it is left out.
      if (row.closest('[data-when][hidden]')) markSaved(formOf(row));
      else refused ??= row;
    }
  }
  return refused;
}

function tell(row) {
  row.dispatchEvent(new Event('kotbo:refused', { bubbles: true }));
  const [refusal] = own(row, '[data-row-refusal]');
  if (!refusal) return;
  notices.error(refusal.textContent);
  refusal.scrollIntoView({ block: 'center' });
}

const held = new WeakSet();
const passing = new WeakSet();

async function send(form, submitter, { taken, removed }) {
  const refused = taken && await takeAll(taken);
  await idle();
  held.delete(form);
  if (refused) {
    tell(refused);
    return;
  }
  // What it still holds goes with it.
  if (removed) for (const row of rowsOf(removed)) markSaved(formOf(row));
  if (!form.isConnected || (submitter && submitter.form !== form)) return;
  // htmx reads the address of the button that has the focus.
  if (submitter && document.activeElement !== submitter) submitter.focus({ preventScroll: true });
  passing.add(form);
  form.requestSubmit(submitter);
  passing.delete(form);
}

// Before htmx hears of it.
document.addEventListener('submit', (event) => {
  const { target: form, submitter } = event;
  if (passing.has(form) || !form.closest(PAGE)) return;
  const hold = () => {
    event.preventDefault();
    event.stopImmediatePropagation();
  };
  if (held.has(form)) {
    hold();
    return;
  }
  const row = rowsOf(document).find((one) => formOf(one) === form);
  if (row && row.dataset.inDraft === undefined) {
    hold();
    queue(row, true);
    return;
  }
  const isRemoval = submitter?.getAttribute('formaction')?.split('?')[0].endsWith('/delete');
  const around = isRemoval ? submitter.closest('[data-row], [data-part-of]') : null;
  const removed = around && rowsOf(around).length ? around : null;
  const taken = row ?? (form.matches('[data-takes-rows]') ? partOf(form) : null);
  if (!count && !removed && !(taken && rowsOf(taken).some(isWaiting))) return;
  hold();
  held.add(form);
  send(form, submitter, { taken, removed });
}, true);

// A click on what leaves the page, or takes out a row that is being kept.
document.addEventListener('click', (event) => {
  if (!count || event.button || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
  const wanted = event.target.closest(`${ROW} [data-removes], a[href]:not([target])`);
  if (!wanted) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  idle().then(() => { if (wanted.isConnected) wanted.click(); });
}, true);

// One more, which the server has at once.
document.addEventListener('htmx:afterRequest', ({ target, detail }) => {
  if (!detail.successful || !target.matches(`${PAGE} [data-adds][hx-post]`)) return;
  target.closest('[data-rows]').dataset.rowsChanged = '';
  showWaiting();
});

begin();
// Drawn again after each change, or once its tab is opened.
document.addEventListener('kotbo:added', begin);
