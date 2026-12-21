// A list of fields that grows: `[data-rows]` holds the rows (`[data-row]`), a
// `<template>` of a new one, and the buttons `[data-adds]` and `[data-removes]`.
// With several kinds of rows, `data-adds="ROLE"` adds a `<template data-kind="ROLE">`.
// `data-most`: how many rows at most. A list without `[data-adds]` only shrinks.
const rowsOf = (list) => list.querySelectorAll('[data-row]');

function limit(list) {
  const isFull = rowsOf(list).length >= Number(list.dataset.most);
  for (const button of list.querySelectorAll('[data-adds]')) button.disabled = isFull;
}

document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-adds], [data-removes]');
  const list = button?.closest('[data-rows]');
  if (!list) return;
  if (button.matches('[data-adds]')) {
    const kind = button.dataset.adds;
    const template = list.querySelector(kind ? `template[data-kind="${kind}"]` : 'template');
    const end = list.querySelector('template');
    end.before(template.content.cloneNode(true));
    end.previousElementSibling.querySelector('select, textarea, input:not([type="hidden"])').focus();
  } else {
    button.closest('[data-row]').remove();
    list.querySelector('[data-adds], [data-removes]')?.focus();
  }
  limit(list);
  list.dispatchEvent(new Event('input', { bubbles: true }));
});
document.querySelectorAll('[data-rows]:has([data-adds])').forEach(limit);
