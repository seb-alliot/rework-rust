// A list of fields that grows: `[data-rows]` holds the rows (`[data-row]`), a
// `<template>` of a new one, and the buttons `[data-adds]` and `[data-removes]`.
// With several kinds of rows, `data-adds="ROLE"` adds a `<template data-kind="ROLE">`.
// A field `data-counts` of a new row holds how many rows there are.
// `data-moves="up"` or `"down"`: swaps the row with its neighbour.
// `<select data-swaps>` in a row: its kind, changed in place. The fields of the
// same name keep their value, those of the other kinds too if they come back.
// `data-most` and `data-least`: how many rows at most, and at least. A list without `[data-adds]` only shrinks.
const rowsOf = (list) => list.querySelectorAll('[data-row]');

const templateOf = (list, kind) => list.querySelector(kind ? `template[data-kind="${kind}"]` : 'template');

function limit(list) {
  const count = rowsOf(list).length;
  const { most, least = 0 } = list.dataset;
  for (const button of list.querySelectorAll('[data-adds]')) button.disabled = count >= Number(most);
  for (const button of list.querySelectorAll('[data-removes]')) button.disabled = count <= Number(least);
}

document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-adds], [data-removes], [data-moves]');
  const list = button?.closest('[data-rows]');
  if (!list) return;
  if (button.matches('[data-adds]')) {
    const kind = button.dataset.adds;
    const end = list.querySelector('template');
    end.before(templateOf(list, kind).content.cloneNode(true));
    const row = end.previousElementSibling;
    for (const field of row.querySelectorAll('[data-counts]')) field.value = rowsOf(list).length;
    row.querySelector(':is(select, textarea, input):not([type="hidden"], [hidden], [data-swaps])').focus();
  } else if (button.matches('[data-moves]')) {
    const row = button.closest('[data-row]');
    const goesUp = button.dataset.moves === 'up';
    const neighbour = goesUp ? row.previousElementSibling : row.nextElementSibling;
    if (!neighbour?.matches('[data-row]')) return;
    if (goesUp) neighbour.before(row);
    else neighbour.after(row);
    button.focus();
  } else {
    button.closest('[data-row]').remove();
    list.querySelector('[data-adds], [data-removes]')?.focus();
  }
  limit(list);
  list.dispatchEvent(new Event('input', { bubbles: true }));
});

// What was written in a row, by the name of the field.
const written = new WeakMap();

function swap(row, kind) {
  const values = written.get(row) ?? new Map();
  const fields = (within) => within.querySelectorAll('[name]:not([data-swaps])');
  for (const { name, value } of fields(row)) values.set(name, value);
  const fresh = templateOf(row.closest('[data-rows]'), kind).content.cloneNode(true).querySelector('[data-row]');
  for (const field of fields(fresh)) if (values.has(field.name)) field.value = values.get(field.name);
  const isOpen = Boolean(row.querySelector('details[open]'));
  for (const details of fresh.querySelectorAll('details')) details.open = isOpen;
  written.set(fresh, values);
  row.replaceWith(fresh);
  fresh.querySelector('[data-swaps]').focus();
  fresh.dispatchEvent(new Event('kotbo:filled', { bubbles: true }));
  fresh.dispatchEvent(new Event('input', { bubbles: true }));
}
document.addEventListener('change', ({ target }) => {
  if (target.matches('[data-rows] [data-row] [data-swaps]')) swap(target.closest('[data-row]'), target.value);
});

document.querySelectorAll('[data-rows]:has([data-adds])').forEach(limit);
