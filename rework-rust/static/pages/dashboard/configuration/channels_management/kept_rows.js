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
import { markSaved, markUnsaved } from 'kotbo/actions';
import { notices } from 'kotbo/notices';
import { isRestoring } from './kept_rows/giving_up.js';
import { idle, isKeeping, queue } from './kept_rows/keeping.js';
import { ROW, asItIs, formOf, isWaiting, kept, own, partOf, rowsOf, showWaiting } from './kept_rows/rows.js';

const PAGE = '#channels-management';
const known = new WeakSet();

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

document.addEventListener('change', ({ target }) => {
  const row = target.closest?.(ROW);
  if (row && !isRestoring()) queue(row);
});
document.addEventListener('input', showWaiting);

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
  if (!isKeeping() && !removed && !(taken && rowsOf(taken).some(isWaiting))) return;
  hold();
  held.add(form);
  send(form, submitter, { taken, removed });
}, true);

// A click on what leaves the page, or takes out a row that is being kept.
document.addEventListener('click', (event) => {
  if (!isKeeping() || event.button || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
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
