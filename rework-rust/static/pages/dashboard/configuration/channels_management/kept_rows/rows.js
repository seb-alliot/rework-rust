// The rows of `kept_rows.js`, and what the server has of each.
import { bodyOf, showEdits } from 'kotbo/actions';

export const ROW = '[data-keeps-row]';

export const formOf = (row) => (row.matches('form') ? row : document.getElementById(row.dataset.partOf));
export const rowsOf = (within) => [...(within.matches?.(ROW) ? [within] : []), ...within.querySelectorAll(ROW)];
// A button holds the rows of its questions.
export const own = (row, wanted) => [...row.querySelectorAll(wanted)].filter((one) => one.closest(ROW) === row);
export const partOf = (form) => [...document.querySelectorAll('[data-part-of]')].find(({ dataset }) => dataset.partOf === form.id);

// --- What the server has of each row

/** What each form held when it was last kept; nothing for one that never was. */
export const kept = new WeakMap();

const contentOf = (form) => JSON.stringify(bodyOf(form));
export const isTicked = (field) => ['checkbox', 'radio'].includes(field.type);
export const valueOf = (field) => (isTicked(field) ? field.checked
  : field.type === 'select-multiple' ? JSON.stringify([...field.selectedOptions].map(({ value }) => value)) : field.value);
const fieldsOf = (form) => [...form.elements].filter(({ name, type }) => name && type !== 'hidden' && type !== 'submit');
export const asItIs = (form) => ({ content: contentOf(form), values: new Map(fieldsOf(form).map((field) => [field, valueOf(field)])) });

export const isWaiting = (row) => kept.get(formOf(row))?.content !== contentOf(formOf(row));

/** What a form takes is saved with it: its button is on while a row waits, or was
 * changed since. */
export function showWaiting() {
  for (const form of document.querySelectorAll('form[data-takes-rows]')) {
    const part = partOf(form);
    const waits = rowsOf(part).some((row) => row.dataset.inDraft !== undefined || isWaiting(row));
    form.toggleAttribute('data-has-rows', waits || Boolean(part.querySelector('[data-rows-changed]')));
    showEdits(form);
  }
}
