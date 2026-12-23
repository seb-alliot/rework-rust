// `/admin/feedback` (`pages/administration/feedback.html`): the answer typed goes
// out alone, or along with the status picked.
const PANEL = '.report-panel';

document.addEventListener('input', ({ target }) => {
  if (!target.matches(`${PANEL} textarea`)) return;
  const send = target.form.querySelector('[type="submit"]');
  send.disabled = !target.value.trim();
  send.title = send.disabled ? send.dataset.why : '';
});

// It isn't sent up: caught on its way down.
document.addEventListener('kotbo:write', ({ target, detail }) => {
  if (!target.closest(PANEL)) return;
  detail.bodies = detail.bodies.map(({ message, status }) => {
    const text = message.trim();
    if (!status) return { content: text };
    return text ? { status, message: text } : { status };
  });
}, { capture: true });
