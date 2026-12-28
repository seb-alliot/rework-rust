// The forms of the server, whose page htmx draws again after each change: a closing
// date is sent once it is left, and what was open stays so.

// Changed one figure at a time: it is only whole once the member leaves it.
document.addEventListener('focusout', ({ target }) => {
  if (!target.matches('[data-closes-form]') || target.disabled) return;
  if (target.validity.badInput) target.value = target.defaultValue;
  if (target.value !== target.defaultValue) target.form.requestSubmit();
});
// A date refused goes back to the one kept.
document.addEventListener('htmx:responseError', ({ target }) => {
  const date = target.querySelector?.(':scope > [data-closes-form]');
  if (date) date.value = date.defaultValue;
});

/** The dates are shown and sent on the clock of the browser. */
function sayZone(within) {
  const { timeZone } = Intl.DateTimeFormat().resolvedOptions();
  if (!timeZone) return;
  for (const date of within.querySelectorAll('[data-closes-form]')) date.form.elements.timezone.value = timeZone;
}

const open = new Set();
document.addEventListener('kotbo:leaves', () => open.clear());
// This event doesn't bubble.
document.addEventListener('toggle', ({ target }) => {
  if (!target.matches('.form-card__part')) return;
  if (target.open) open.add(target.id);
  else if (target.isConnected) open.delete(target.id);
}, true);

// The positions of a message are in the order they are picked in.
const picked = new WeakMap();
const orderOf = (select) => [...select.selectedOptions].map(({ value }) => value);
const followOrder = (within) => {
  for (const select of within.querySelectorAll('.modal select[name="forms"]')) picked.set(select, orderOf(select));
};
document.addEventListener('input', ({ target }) => {
  if (!picked.has(target)) return;
  const before = picked.get(target);
  for (const option of [...target.selectedOptions]) if (!before.includes(option.value)) target.append(option);
  picked.set(target, orderOf(target));
}, true);

function follow(within) {
  sayZone(within);
  followOrder(within);
}
follow(document);

document.addEventListener('kotbo:replaced', ({ target }) => {
  for (const id of open) {
    const part = document.getElementById(id);
    if (part) part.open = true;
  }
  follow(target);
});
