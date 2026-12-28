// The Escape key gives up what was written in a row since it was kept.
import { markSaved } from 'kotbo/actions';
import { ROW, formOf, isTicked, kept, own, showWaiting, valueOf } from './rows.js';
import { idle, showRefusal } from './keeping.js';

let isBusy = false;
/** Whether the fields are being written back: their changes aren't kept. */
export const isRestoring = () => isBusy;

function put(field, value) {
  if (isTicked(field)) field.checked = value;
  else if (field.type === 'select-multiple') {
    const picked = JSON.parse(value);
    for (const option of field.options) option.selected = picked.includes(option.value);
  } else field.value = value;
}

function restore(form, { values }) {
  isBusy = true;
  // In their order: the first ones change what the next ones offer.
  for (const [field, value] of values) {
    if (valueOf(field) === value || (field.type === 'radio' && !value)) continue;
    put(field, value);
    field.dispatchEvent(new Event('change', { bubbles: true }));
  }
  isBusy = false;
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
