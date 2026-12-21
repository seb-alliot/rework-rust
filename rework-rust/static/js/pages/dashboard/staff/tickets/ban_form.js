// The form that bans a member from the tickets: its suggested reasons fill the
// field, and the duration picked is sent in days, `null` for ever.
const DAYS = { day: 1, week: 7, month: 30, forever: null };

const form = document.querySelector('[data-ticket-ban]');
const reason = form.elements.reason;
const reasons = [...form.querySelectorAll('[data-reason]')];

function pressReasons() {
  for (const button of reasons) button.setAttribute('aria-pressed', String(button.dataset.reason === reason.value));
}

for (const button of reasons) {
  button.addEventListener('click', () => {
    reason.value = reason.value === button.dataset.reason ? '' : button.dataset.reason;
    pressReasons();
  });
}
reason.addEventListener('input', pressReasons);

form.addEventListener('kotbo:write', (event) => {
  const choice = form.elements.duration.value;
  const days = choice === 'custom' ? Number(form.elements.customDays.value) : DAYS[choice];
  for (const body of event.detail.bodies) body.durationDays = days;
});
