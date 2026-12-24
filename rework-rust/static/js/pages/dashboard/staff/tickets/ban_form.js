// The form that bans a member from the tickets: its suggested reasons fill the
// field.
const FORM = '[data-ticket-ban]';

function pressReasons(form) {
  const { reason } = form.elements;
  for (const button of form.querySelectorAll('[data-reason]')) button.setAttribute('aria-pressed', String(button.dataset.reason === reason.value));
}

document.addEventListener('click', ({ target }) => {
  const button = target.closest(`${FORM} [data-reason]`);
  if (!button) return;
  const { form } = button;
  const { reason } = form.elements;
  reason.value = reason.value === button.dataset.reason ? '' : button.dataset.reason;
  pressReasons(form);
});

document.addEventListener('input', ({ target }) => {
  if (target.matches(`${FORM} [name="reason"]`)) pressReasons(target.form);
});
