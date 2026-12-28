// A list of fields that grows: `[data-rows]` holds the rows (`[data-row]`), a
// `<template>` of a new one, and the buttons `[data-adds]` and `[data-removes]`.
// With several kinds of rows, `data-adds="ROLE"` adds a `<template data-kind="ROLE">`.
// A field `data-counts` of a new row holds how many rows there are.
// A `[data-adds]` with `hx-get` or `hx-post` asks the server for the row instead of a template.
// With `data-full`, it stays turned off: the server takes no more of them for now.
// `data-moves="up"` or `"down"`: swaps the row with its neighbour. The server does it
// when the button sends a form.
// `<select data-swaps>` in a row: its kind, changed in place. The fields of the
// same name keep their value, those of the other kinds too if they come back.
// In an added row, `NEW` in `id`, `for`, `name` and `aria-describedby` becomes a
// number of its own, then `kotbo:added` is sent from it.
// A row may hold a list of its own.
// `data-numbered="Rule {n}"` in a row: its text, `{n}` being its place, from
// `data-numbered-from` of the list, 1 if it has none. `data-numbered-label`: the
// same, read out, and as the placeholder of a field that has one.
// `data-names="content.sections"`, on a list: the fields `data-field="title"` of its rows
// are sent as `content.sections_0_title`, and `[data-place]` says the place of each, as
// `formulaires/shared/page_form` reads the lines of a `List`.
// `data-ends`, on a list: a row that can't go further has its button turned off.
// `data-most` and `data-least`: how many rows at most, and at least. A list without `[data-adds]` only shrinks.
const ownOf = (list, wanted) => [...list.querySelectorAll(wanted)].filter((one) => one.parentElement.closest('[data-rows]') === list);

const rowsOf = (list) => ownOf(list, '[data-row]');

const templateOf = (list, kind) => ownOf(list, kind ? `template[data-kind="${kind}"]` : 'template')[0];

let added = 0;

function numbered(row) {
  added += 1;
  for (const name of ['id', 'for', 'name', 'aria-describedby']) {
    for (const one of [row, ...row.querySelectorAll(`[${name}*="NEW"]`)]) {
      const value = one.getAttribute(name);
      if (value?.includes('NEW')) one.setAttribute(name, value.replace('NEW', `new${added}`));
    }
  }
}

function number(list) {
  const first = Number(list.dataset.numberedFrom ?? 1);
  const rows = rowsOf(list);
  rows.forEach((row, at) => {
    const own = (wanted) => [...row.querySelectorAll(wanted)].filter((one) => one.closest('[data-rows]') === list);
    for (const one of own('[data-numbered]')) one.textContent = one.dataset.numbered.replace('{n}', at + first);
    for (const one of own('[data-numbered-label]')) {
      const label = one.dataset.numberedLabel.replace('{n}', at + first);
      one.setAttribute('aria-label', label);
      if (one.hasAttribute('placeholder')) one.placeholder = label;
    }
    const { names } = list.dataset;
    if (names) {
      for (const field of own('[data-field]')) field.name = `${names}_${at}_${field.dataset.field}`;
      for (const place of own('[data-place]')) Object.assign(place, { name: names, value: at });
    }
    if (list.dataset.ends === undefined) return;
    for (const button of own('[data-moves]')) button.disabled = button.dataset.moves === 'up' ? at === 0 : at === rows.length - 1;
  });
}

function limit(list) {
  const count = rowsOf(list).length;
  const { most, least = 0 } = list.dataset;
  for (const button of ownOf(list, '[data-adds]')) button.disabled = count >= Number(most) || button.dataset.full !== undefined;
  for (const button of ownOf(list, '[data-removes]')) button.disabled = count <= Number(least);
  number(list);
}

document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-adds], [data-removes], [data-moves]');
  const list = button?.closest('[data-rows]');
  if (!list || button.matches('[data-adds]:is([hx-get], [hx-post]), [type="submit"]')) return;
  if (button.matches('[data-adds]')) {
    const kind = button.dataset.adds;
    const end = templateOf(list);
    const content = templateOf(list, kind).content.cloneNode(true);
    numbered(content.firstElementChild);
    end.before(content);
    const row = end.previousElementSibling;
    for (const field of row.querySelectorAll('[data-counts]')) field.value = rowsOf(list).length;
    row.querySelectorAll('[data-rows]').forEach(limit);
    row.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
    row.querySelector(':is(select, textarea, input):not([type="hidden"], [hidden], [data-swaps])')?.focus();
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
    ownOf(list, '[data-adds], [data-removes]')[0]?.focus();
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

function prepare(within) {
  within.querySelectorAll('[data-rows]:has([data-adds])').forEach(limit);
  within.querySelectorAll('[data-rows]').forEach(number);
}
prepare(document);
// A part drawn again by `live_parts.js`.
document.addEventListener('kotbo:replaced', ({ target }) => {
  prepare(target);
  // A row the server sent, put beside what holds `[data-adds]`.
  const list = target.closest('[data-rows]');
  if (list) limit(list);
});
