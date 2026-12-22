// `components/giveaways/look_fields.html`: the texts in which words are
// replaced, each with a way back to the usual one, and the emoji of the button.
import { LOOK } from './known.js';

const fieldOf = (holder) => holder.querySelector('textarea');

function showReset(holder) {
  const { usual } = holder.dataset;
  holder.querySelector('[data-resets]').hidden = usual === undefined || fieldOf(holder).value === usual;
}

function showClear(container) {
  for (const button of container.querySelectorAll('[data-clears-emoji]')) button.hidden = !button.parentElement.querySelector('input').value;
}

document.addEventListener('input', ({ target }) => {
  const holder = target.closest?.('[data-text]');
  if (!holder) return;
  // A text on one line holds no line break, pasted ones included.
  if (holder.hasAttribute('data-single') && target.value.includes('\n')) target.value = target.value.replace(/\s*\n\s*/g, ' ');
  showReset(holder);
});

document.addEventListener('change', ({ target }) => {
  if (target.closest?.('.giveaway-emoji')) showClear(target.closest('.giveaway-emoji'));
});

document.addEventListener('keydown', (event) => {
  if (event.key === 'Enter' && event.target.closest?.('[data-single]')) event.preventDefault();
});

document.addEventListener('click', ({ target }) => {
  const resets = target.closest('[data-resets]');
  const clears = target.closest('[data-clears-emoji]');
  if (resets) {
    const holder = resets.closest('[data-text]');
    write(fieldOf(holder), holder.dataset.usual);
  } else if (clears) {
    const holder = clears.parentElement;
    write(holder.querySelector('input'), '');
    holder.dispatchEvent(new Event('kotbo:filled', { bubbles: true }));
  }
});

function write(field, value) {
  field.value = value;
  for (const type of ['input', 'change']) field.dispatchEvent(new Event(type, { bubbles: true }));
}

/**
 * Writes in the fields of `container` those of `values` they are named after.
 * `usual`: the texts to come back to, if they are known.
 */
export function fill(container, values, usual) {
  for (const key of Object.keys(values)) {
    const field = container.querySelector(`[name="${key}"]`);
    const holder = field?.closest('[data-text]');
    if (!field || (!holder && !LOOK.includes(key))) continue;
    field.value = values[key] ?? '';
    if (!holder) continue;
    if (typeof usual?.[key] === 'string') holder.dataset.usual = usual[key];
    else delete holder.dataset.usual;
    showReset(holder);
  }
  container.dispatchEvent(new Event('kotbo:filled', { bubbles: true }));
  showClear(container);
}

/** The look written in `container`. */
export const read = (container) => Object.fromEntries(LOOK.map((key) => [key, container.querySelector(`[name="${key}"]`).value]));
