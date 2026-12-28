// The articles a report names: those ticked are shown below, and one has to be.

export function followRules(form) {
  const rules = [...form.querySelectorAll('input[data-rule]')];
  const picked = rules.filter((rule) => rule.checked);
  const { some, none } = form.querySelector('[data-rules]').dataset;
  form.querySelector('[data-rules-summary]').textContent = picked.length ? some.replace('{count}', picked.length) : none;
  const ids = new Set(picked.map((rule) => rule.value));
  for (const chip of form.querySelectorAll('[data-chip]')) chip.hidden = !ids.has(chip.dataset.chip);
  rules.find((rule) => !rule.hidden)?.setCustomValidity(picked.length ? '' : form.dataset.selectRule);
}
