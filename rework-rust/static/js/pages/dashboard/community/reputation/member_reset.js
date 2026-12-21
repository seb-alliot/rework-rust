// The points of one member taken away: it asks first, naming them.
const form = document.querySelector('[data-resets-member]');
const box = form.querySelector('[data-member-search]');
const submit = form.querySelector('[type="submit"]');
const { userId } = form.elements;

form.addEventListener('change', () => {
  submit.disabled = !userId.value;
  form.dataset.confirms = form.dataset.asks.replace('{name}', () => box.querySelector('input').value);
});
form.addEventListener('kotbo:written', () => queueMicrotask(() => box.dispatchEvent(new Event('kotbo:clear'))));
