// The switch of each command, written in its rule. A command turned on with no
// restriction has no rule: nothing is sent for it.
const form = document.querySelector('[data-command-switches]');

form?.addEventListener('change', () => {
  for (const rule of form.querySelectorAll('[data-item]')) {
    const isOn = rule.parentElement.querySelector('[role="switch"]').checked;
    rule.querySelector('[name="enabled"]').value = isOn;
    rule.disabled = isOn && rule.dataset.restricted === undefined;
  }
});
