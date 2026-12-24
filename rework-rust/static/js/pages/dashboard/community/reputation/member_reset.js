// The points of one member taken away: it asks first, naming them.
const formOf = (target) => target.closest?.('[data-resets-member]');

function check(form) {
  const submit = form.querySelector('[type="submit"]');
  submit.disabled = !form.elements.userId.value;
  submit.dataset.confirms = form.dataset.asks.replace('{name}', () => form.querySelector('[role="combobox"]').value);
}

document.addEventListener('change', ({ target }) => {
  const form = formOf(target);
  if (form) check(form);
});
document.addEventListener('kotbo:says', ({ target }) => {
  const box = formOf(target)?.querySelector('[data-member-search]');
  if (box) queueMicrotask(() => box.dispatchEvent(new Event('kotbo:clear')));
});
