// The tests of the welcome: the day one started, written the browser's way,
// and, in the window of a test, the letter of each version, what it is, and
// the share of the newcomers it gets.
import { notices } from 'kotbo/notices';

const LETTERS = 'ABCD';
/** The control and the version it is compared to always stay. */
const KEPT = 2;

for (const status of document.querySelectorAll('[data-since]')) {
  const day = new Date(status.dataset.since).toLocaleDateString(document.documentElement.lang, { day: 'numeric', month: 'short' });
  status.querySelector('.badge').textContent = status.dataset.running.replace('{date}', day);
}

function letter(form) {
  const rows = [...form.querySelectorAll('[data-row]')];
  const weightOf = (row) => Number(row.querySelector('[name="weight"]').value) || 0;
  const total = rows.reduce((sum, row) => sum + weightOf(row), 0);
  const { share, control, variant, controlMessage, variantMessage } = form.dataset;
  rows.forEach((row, at) => {
    const part = (name) => row.querySelector(`[data-part="${name}"]`);
    part('key').textContent = LETTERS[at];
    part('kind').textContent = at ? variant : control;
    part('share').textContent = share.replace('{value}', total ? Math.round((weightOf(row) / total) * 100) : 0);
    row.querySelector('[name="message"]').placeholder = at ? variantMessage : controlMessage;
    row.querySelector('[data-removes]').hidden = at < KEPT;
  });
}

for (const form of document.querySelectorAll('[data-test-form]')) {
  letter(form);
  form.addEventListener('input', () => letter(form));
  // A new version is named after its letter.
  form.addEventListener('kotbo:added', ({ target }) => {
    const name = target.querySelector('[name="name"]');
    name.value = name.value.replace('{key}', LETTERS[[...form.querySelectorAll('[data-row]')].indexOf(target)]);
    letter(form);
  });
  form.addEventListener('submit', (event) => {
    // A version without a weight gets the smallest one.
    for (const weight of form.querySelectorAll('[name="weight"]')) weight.value = Number(weight.value) || 1;
    if (form.querySelector('[name="name"]').value.trim()) return;
    event.preventDefault();
    event.stopPropagation();
    notices.error(form.dataset.refusesNameless);
  });
}
