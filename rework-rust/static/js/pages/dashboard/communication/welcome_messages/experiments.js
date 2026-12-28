// The tests of the welcome: the day one started, written the browser's way,
// and, in the window of a test, the letter of each version, what it is, and
// the share of the newcomers it gets.
const LETTERS = 'ABCD';
/** The control and the version it is compared to always stay. */
const KEPT = 2;

function letter(form) {
  const rows = [...form.querySelectorAll('[data-row]')];
  const weightOf = (row) => Number(row.querySelector('[name$="_weight"]').value) || 0;
  const total = rows.reduce((sum, row) => sum + weightOf(row), 0);
  const { share, control, variant, controlMessage, variantMessage } = form.dataset;
  rows.forEach((row, at) => {
    const part = (name) => row.querySelector(`[data-part="${name}"]`);
    part('key').textContent = LETTERS[at];
    part('kind').textContent = at ? variant : control;
    part('share').textContent = share.replace('{value}', total ? Math.round((weightOf(row) / total) * 100) : 0);
    row.querySelector('[name$="_message"]').placeholder = at ? variantMessage : controlMessage;
    row.querySelector('[data-removes]').hidden = at < KEPT;
  });
}

function prepare(within) {
  for (const status of within.querySelectorAll('[data-since][data-running]')) {
    const { since, zone, running } = status.dataset;
    const day = new Date(since).toLocaleDateString(document.documentElement.lang, { day: 'numeric', month: 'short', timeZone: zone });
    status.querySelector('.badge').textContent = running.replace('{date}', day);
  }
  within.querySelectorAll('[data-test-form]').forEach(letter);
}

document.addEventListener('input', ({ target }) => {
  const form = target.closest('[data-test-form]');
  if (form) letter(form);
});
document.addEventListener('kotbo:added', ({ target }) => {
  const form = target.closest('[data-test-form]');
  if (form) letter(form);
  else prepare(target);
});
prepare(document);
