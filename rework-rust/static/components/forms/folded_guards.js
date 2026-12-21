// `folded_guards.html`: says on the closed block how many of its settings are
// set, and opens it on the one that is wrong.
const isSet = (field) =>
  (field.type === 'select-multiple' ? field.selectedOptions.length > 0 : Number(field.value) > Number(field.dataset.countsOver));

function tell(block) {
  const fields = [...block.querySelectorAll('[data-counts-over], select[multiple]')];
  const isWrong = fields.some((field) => !field.validity.valid);
  const count = fields.filter(isSet).length;
  const { some, none, wrong } = block.dataset;
  const said = block.querySelector('[data-said]');
  said.textContent = isWrong ? wrong : count ? some.replace('{count}', count) : none;
  said.classList.toggle('badge--danger', isWrong);
  said.classList.toggle('badge--success', !isWrong && count > 0);
}

const blocks = document.querySelectorAll('[data-folded-guards]');
for (const block of blocks) {
  for (const type of ['input', 'change']) block.addEventListener(type, () => tell(block));
  // The browser can't lead to a field it doesn't show.
  block.addEventListener('invalid', () => { block.open = true; }, { capture: true });
  tell(block);
}
