// `/admin/billing` (`components/admin/billing_panel.html`): the plan picked and
// the server written are named in what is asked first.
document.addEventListener('input', ({ target }) => {
  const plan = target.closest('[data-changes-plan]');
  const button = target.form?.querySelector('[data-question]');
  if (!button) return;
  const asks = (name, value) => { button.dataset.confirms = button.dataset.question.replaceAll(name, value); };
  if (plan) {
    const { value: picked } = target.form.elements.plan;
    asks('{plan}', picked);
    button.textContent = button.dataset.said.replace('{plan}', picked);
    button.disabled = picked === plan.dataset.changesPlan;
    button.title = button.disabled ? button.dataset.why : '';
  } else if (target.closest('[data-moves]')) {
    asks('{target}', target.value.trim());
  }
});
