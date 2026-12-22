// The form of a list: filled for a new one or with the list a menu names,
// checked before it goes, and sent as the bot takes it.
const dialog = document.getElementById('dl-list-dialog');
const form = document.getElementById('dl-list-form');
const KEY = /^[A-Z][A-Z0-9]{1,9}$/;

const keyOf = () => form.elements.key.value.trim().toUpperCase();

function open(list) {
  const { api, page, titleNew, titleChanged } = form.dataset;
  const submit = document.getElementById('dl-list-submit');
  const hint = document.getElementById('dl-list-key-help');
  form.reset();
  form.dataset.writes = list ? `PATCH ${api}/${encodeURIComponent(list.id)}` : `POST ${api}`;
  // A new list opens once it is made.
  if (list) delete form.dataset.goesTo;
  else form.dataset.goesTo = `${page}/{list.id}`;
  form.elements.name.value = list?.name ?? '';
  form.elements.key.value = list?.key ?? '';
  form.elements.description.value = list?.description ?? '';
  for (const box of form.querySelectorAll('[name="modules"]')) box.checked = Boolean(list?.modules.includes(box.value));
  dialog.querySelector('.modal__title').textContent = list ? titleChanged : titleNew;
  submit.textContent = list ? submit.dataset.changed : submit.dataset.new;
  hint.textContent = list ? hint.dataset.changed : hint.dataset.new;
  document.getElementById('dl-list-starts').hidden = Boolean(list);
  document.getElementById('dl-list-error').hidden = true;
  dialog.showModal();
}

document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-does]');
  if (!button || !form) return;
  if (button.dataset.does === 'new-list') open();
  else if (button.dataset.does === 'edit-list') open(JSON.parse(button.closest('[data-list]').dataset.list));
});

// Caught on its way down: a form refused isn't sent.
form?.addEventListener('submit', (event) => {
  const { nameNeeded, keyRefused } = form.dataset;
  const key = keyOf();
  const refusal = (!form.elements.name.value.trim() && nameNeeded) || (key && !KEY.test(key) && keyRefused) || '';
  const error = document.getElementById('dl-list-error');
  error.textContent = refusal;
  error.hidden = !refusal;
  if (!refusal) return;
  event.preventDefault();
  event.stopPropagation();
}, { capture: true });

form?.addEventListener('kotbo:write', ({ detail }) => {
  const key = keyOf();
  const isNew = form.dataset.writes.startsWith('POST');
  detail.bodies[0] = {
    name: form.elements.name.value,
    description: form.elements.description.value || null,
    modules: [...form.querySelectorAll('[name="modules"]:checked')].map((box) => box.value),
    // Without a key, the bot draws one from the name.
    ...(key ? { key } : {}),
    ...(isNew ? { columns: JSON.parse(form.dataset.firstSteps) } : {}),
  };
});
