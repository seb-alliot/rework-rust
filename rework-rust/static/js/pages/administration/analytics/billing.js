// `/admin/billing` (`components/admin/billing_panel.html`): the plan picked and
// the server written are named in what is asked first.
document.addEventListener('input', ({ target }) => {
  const plan = target.closest('[data-changes-plan]');
  const move = target.closest('[data-moves]');
  if (plan) {
    const picked = plan.elements.plan.value;
    const button = plan.querySelector('.btn');
    plan.dataset.confirms = plan.dataset.question.replaceAll('{plan}', picked);
    button.textContent = button.dataset.said.replace('{plan}', picked);
    button.disabled = picked === plan.dataset.changesPlan;
    button.title = button.disabled ? button.dataset.why : '';
  } else if (move) {
    move.dataset.confirms = move.dataset.question.replaceAll('{target}', target.value.trim());
  }
});
