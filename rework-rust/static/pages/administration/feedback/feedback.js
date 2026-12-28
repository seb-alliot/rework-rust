// `/admin/feedback` (`pages/administration/feedback.html`): the answer typed goes
// out alone, or along with the status picked. The lines picked are given a status
// together: what they are asked first says how many they are.
const PANEL = '.report-panel';

document.addEventListener('input', ({ target }) => {
  if (!target.matches(`${PANEL} textarea`)) return;
  const send = target.form.querySelector('[data-why]');
  send.disabled = !target.value.trim();
  send.title = send.disabled ? send.dataset.why : '';
});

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
document.addEventListener('reset', ({ target }) => {
  if (target.id !== 'feedback-selection') return;
  target.querySelector('[data-checks-all]').indeterminate = false;
  // The boxes are emptied after this.
  setTimeout(showPicked);
});
