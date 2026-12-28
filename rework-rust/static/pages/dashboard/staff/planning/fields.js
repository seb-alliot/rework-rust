// The fields of an item changed where they are shown, each one saved by itself:
//   <input name="title" data-saves="…">   the address it is sent to once it is left, or
//                                         on Enter; Escape puts back what it held
//   data-redraws                          the rest of the sheet depends on it
import { sendForm } from 'kotbo/planning-forms';

/** What each field held before it was changed. */
const held = new WeakMap();
const edited = new WeakSet();

const fieldOf = ({ target }) => (target.matches?.('[data-saves]') ? target : null);

function putBack(field) {
  edited.delete(field);
  field.value = held.get(field);
}

async function save(field) {
  if (!edited.has(field)) return;
  const before = held.get(field);
  const value = field.value.trim();
  // A date half typed reads as an empty one.
  if (field.validity.badInput || (field.required && !value)) return putBack(field);
  edited.delete(field);
  if (field.value === before) return;
  held.set(field, field.value);
  const isSaved = await sendForm('plan-fields', field.dataset.saves, { [field.name]: value }, { isQuiet: !('redraws' in field.dataset) });
  if (isSaved || edited.has(field)) return;
  held.set(field, before);
  putBack(field);
}

document.addEventListener('focusin', (event) => {
  const field = fieldOf(event);
  if (field && !edited.has(field)) held.set(field, field.value);
});
document.addEventListener('input', (event) => {
  const field = fieldOf(event);
  if (field) edited.add(field);
});
// A date is typed part by part: it waits to be left.
document.addEventListener('change', (event) => {
  const field = fieldOf(event);
  if (field && field.type !== 'datetime-local') save(field);
});
document.addEventListener('focusout', (event) => {
  const field = fieldOf(event);
  if (field) save(field);
});
// Before the dialog or the bubble closes on Escape.
document.addEventListener('keydown', (event) => {
  const field = fieldOf(event);
  if (!field) return;
  if (event.key === 'Escape' && edited.has(field)) {
    event.preventDefault();
    event.stopPropagation();
    putBack(field);
  } else if (event.key === 'Enter' && field.localName === 'input') {
    event.preventDefault();
    field.blur();
  }
}, { capture: true });
