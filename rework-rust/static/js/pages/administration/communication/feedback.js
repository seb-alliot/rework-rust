// `/admin/feedback` (`pages/administration/feedback.html`): the answer typed goes
// out alone, or along with the status picked. The lines picked are given a status
// together: what they are asked first says how many they are.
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

function showPicked() {
  const form = document.getElementById('feedback-selection');
  if (!form) return;
  const count = form.querySelectorAll('[name="ids"]:checked').length;
  const inWords = ({ one, many }) => (count === 1 ? one : many).replace('{count}', count);
  const said = form.querySelector('[data-picked]');
  said.textContent = count ? inWords(said.dataset) : said.dataset.none;
  form.querySelector('[data-picked-statuses]').hidden = !count;
  for (const status of form.querySelectorAll('[data-picked-statuses] button')) status.dataset.confirms = inWords(status.dataset);
}
document.addEventListener('change', ({ target }) => {
  if (target.closest('#feedback-selection')) showPicked();
});
document.addEventListener('kotbo:replaced', showPicked);
showPicked();
// What was picked is done, even when no line changed and the list stays as it is.
document.addEventListener('kotbo:written', ({ target }) => {
  const form = target.closest('#feedback-selection');
  if (!form) return;
  form.reset();
  form.querySelector('[data-checks-all]').indeterminate = false;
  showPicked();
});
