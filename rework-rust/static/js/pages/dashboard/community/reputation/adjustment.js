// Points given or taken by the staff: one dialog, opened for a member of the
// ranking or for one to look for.
const dialog = document.getElementById('reputation-adjustment');
const form = dialog.querySelector('form');
const part = (name) => dialog.querySelector(`[data-part="${name}"]`);
const search = dialog.querySelector('[data-member-search]');
const hint = document.getElementById('adjusted-amount-help');
const said = JSON.parse(dialog.dataset.said);
const { userId, amount, reason, direction } = form.elements;
const submit = part('submit');

function check() {
  const isGiven = direction.value === 'add';
  const count = amount.validity.valid ? Number(amount.value) : 0;
  hint.textContent = isGiven ? said.addHint : said.removeHint;
  submit.textContent = (isGiven ? said.add : said.remove).replace('{count}', count);
  submit.disabled = !userId.value || !form.checkValidity();
}

document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-adjusts]');
  if (!button) return;
  const { adjusts: member, name } = button.dataset;
  form.reset();
  search.dispatchEvent(new Event('kotbo:clear'));
  userId.value = member;
  part('search').hidden = Boolean(member);
  part('who').textContent = name ?? said.anyone;
  check();
  dialog.showModal();
});
form.addEventListener('kotbo:write', ({ detail }) => {
  const sign = direction.value === 'add' ? 1 : -1;
  detail.bodies = detail.bodies.map((body) => ({ ...body, amount: sign * body.amount, reason: reason.value.trim() || null }));
});
for (const type of ['input', 'change']) form.addEventListener(type, check);
