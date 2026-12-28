// The editor of an event. htmx sends its forms: the settings, then one for each
// question or challenge. This script fills in what the server can't know, the zone
// of the browser, shows what follows a field, numbers the rows, and saves the
// edited ones along with the settings.
import { guardNew, isEdited, markSaved } from 'kotbo/actions';
import { onPage } from 'kotbo/page';

const rowsOf = (list) => [...list.querySelectorAll(':scope > [data-row]')];

// ── Settings ─────────────────────────────────────────────────────────────────

// Another page has a form of this name.
const settings = () => document.querySelector('.event-editor > #event-form');

/** The dates are shown, and sent, on the clock of the browser. */
function writeZone(form) {
  const field = form.elements.timezone;
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  if (!zone || field.value === zone) return;
  field.value = zone;
  markSaved(form);
}

function describe(row) {
  const picked = row.querySelector(`[name="${row.dataset.describes}"]:checked`)?.value;
  row.querySelector('.settings-row__description').textContent = JSON.parse(row.dataset.descriptions)[picked] ?? '';
}

function follow(form) {
  // A tournament played in teams reads the first fields of its form.
  const hint = form.querySelector('[data-team-hint]');
  const size = form.elements.team_size;
  if (hint && size) hint.textContent = Number(size.value) > 1 ? hint.dataset.teamHint : hint.dataset.aloneHint;
  const role = form.querySelector('[data-goal-role]');
  if (role) role.hidden = !(Number(form.elements.goal_eggs.value) > 0);
}

document.addEventListener('input', ({ target }) => {
  if (target.form && target.form === settings()) follow(target.form);
});
document.addEventListener('change', ({ target }) => {
  const row = target.closest('.event-editor [data-describes]');
  if (row?.dataset.describes === target.name) describe(row);
});
document.addEventListener('kotbo:replaced', ({ target }) => {
  if (target.id === 'event-form' && target === settings()) writeZone(target);
});

// ── Rows ─────────────────────────────────────────────────────────────────────

/** Gives the rows of `list` their place, and a question a right answer. */
function number(list) {
  const rows = rowsOf(list);
  rows.forEach((row, at) => {
    const own = (wanted) => [...row.querySelectorAll(wanted)].filter((one) => one.closest('[data-list]') === list);
    for (const one of own('[data-numbered]')) one.textContent = one.dataset.numbered.replace('{n}', at + 1);
    for (const one of own('[data-numbered-label]')) one.setAttribute('aria-label', one.dataset.numberedLabel.replace('{n}', at + 1));
    if (list.dataset.least) for (const button of own('[data-takes-off]')) button.disabled = rows.length <= Number(list.dataset.least);
  });
  const title = list.closest('.section-card')?.querySelector('[data-counts-rows]');
  if (title && list.id === 'event-rows') title.textContent = title.dataset.countsRows.replace('{count}', rows.length);
  const marks = [...list.querySelectorAll(':scope > .event-option > [type="radio"]')];
  if (marks.length && !marks.some((mark) => mark.checked)) marks[0].checked = true;
}

const lists = new MutationObserver((changes) => {
  for (const list of new Set(changes.map(({ target }) => target))) {
    if (!list.matches('[data-list]')) continue;
    number(list);
    // Also forgets the edits of the rows that left the page.
    guardNew(list);
  }
});
/** Those of the event shown, if it has any. */
let rows = null;
// A question just drawn: nothing in its own list changed.
document.addEventListener('kotbo:replaced', ({ target }) => {
  if (rows?.contains(target)) target.querySelectorAll('[data-list]').forEach(number);
});

document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-takes-off]');
  if (!button) return;
  const { form } = button;
  button.closest('[data-row]').remove();
  if (form?.isConnected) form.dispatchEvent(new Event('input', { bubbles: true }));
});
// An option that comes is an edit too.
document.addEventListener('kotbo:added', ({ target }) => {
  if (target.matches('.event-option')) target.closest('form').dispatchEvent(new Event('input', { bubbles: true }));
});

// The same file can then be read again.
document.addEventListener('htmx:afterRequest', ({ detail: { elt } }) => {
  if (elt.matches('form[data-empties]')) elt.reset();
});

// ── Saving everything ────────────────────────────────────────────────────────

/** Saves the form of a row; whether it is. */
const save = (row) => new Promise((done) => {
  if (!row.reportValidity()) return done(false);
  row.addEventListener('htmx:afterRequest', ({ detail: { xhr } }) => {
    done(Boolean(xhr.getResponseHeader('HX-Trigger')?.includes('kotbo:saved')));
  }, { once: true });
  window.htmx.trigger(row, 'submit');
});

// The buttons of the page are for the whole event: what was written in its rows
// goes first, in their order.
document.addEventListener('htmx:confirm', async (event) => {
  const { verb, elt, issueRequest } = event.detail;
  if (verb !== 'post' || elt !== settings() || !rows) return;
  const edited = rowsOf(rows).filter((row) => row.dataset.isNew !== undefined || isEdited(row));
  if (!edited.length) return;
  event.preventDefault();
  for (const row of edited) if (!await save(row)) return;
  issueRequest(true);
});

onPage('.event-editor', (editor) => {
  lists.disconnect();
  rows = document.getElementById('event-rows');
  if (rows) {
    editor.querySelectorAll('[data-list]').forEach(number);
    lists.observe(rows, { childList: true, subtree: true });
  }
  writeZone(settings());
  follow(settings());
});
