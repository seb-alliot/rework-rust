// The editor of an event. Its form is sent by `declared_actions.js`; this
// script gives it the shapes the bot takes (instants, the options of a
// question and the place of the right one), keeps the rows of a quiz in order,
// and reads the questions of a CSV file.
import { notices } from 'kotbo/notices';

const form = document.getElementById('event-form');
const publish = document.querySelector('button[form="event-form"][data-writes]');

/** Writes `value` at `config.endTime` and the like. */
function setAt(body, path, value) {
  const keys = path.split('.');
  const last = keys.pop();
  keys.reduce((part, key) => (part[key] ??= {}), body)[last] = value;
}

/** What the form sends, as the bot reads it. */
function shape({ detail }) {
  const [body] = detail.bodies;
  // A date of the page has no zone: the bot would read it as UTC.
  for (const field of form.querySelectorAll('[data-local-instant]:not(:disabled)')) {
    const date = new Date(field.value);
    if (field.value && !Number.isNaN(date.getTime())) setAt(body, field.name, date.toISOString());
  }
  // Without a trigger, nothing is left to wait for.
  if (!body.triggerType || body.triggerValue === '') body.triggerValue = null;
  // One line by box of the calendar, the empty ones too: they keep the order.
  for (const field of form.querySelectorAll('[data-each-line]')) setAt(body, field.name, field.value.split('\n'));
  for (const question of body.questions ?? []) {
    const options = question.options ?? [];
    question.correctOptionIndex = Math.max(0, options.findIndex((option) => option.correct));
    question.options = options.map((option) => option.text);
  }
}
form.addEventListener('kotbo:write', shape);
publish.addEventListener('kotbo:write', shape);

// ── What follows a field ─────────────────────────────────────────────────────

function describe(row) {
  const picked = form.querySelector(`[name="${row.dataset.describes}"]:checked`)?.value;
  row.querySelector('.settings-row__description').textContent = JSON.parse(row.dataset.descriptions)[picked] ?? '';
}

/** A tournament played in teams reads the first fields of its form. */
function showTeamHint() {
  const hint = form.querySelector('[data-team-hint]');
  const size = form.elements['config.tournament.teamSize'];
  if (hint && size) hint.textContent = Number(size.value) > 1 ? hint.dataset.teamHint : hint.dataset.aloneHint;
}

function showGoalRole() {
  const role = form.querySelector('[data-goal-role]');
  if (role) role.hidden = !(Number(form.elements['config.goalEggs'].value) > 0);
}

/** How many rows each list has, and a right answer for every question. */
function followRows() {
  for (const title of form.querySelectorAll('[data-counts-rows]')) {
    const rows = title.closest('[data-rows]').querySelectorAll(':scope > .section-card__body > [data-row]');
    title.textContent = title.dataset.countsRows.replace('{count}', rows.length);
  }
  for (const options of form.querySelectorAll('.event-options')) {
    const marks = [...options.querySelectorAll('input[type="radio"]')];
    if (marks.length && !marks.some((mark) => mark.checked)) marks[0].checked = true;
  }
}

form.addEventListener('input', () => {
  showTeamHint();
  showGoalRole();
  followRows();
});

form.addEventListener('change', ({ target }) => {
  if ('setsTrigger' in target.dataset) form.elements.triggerType.value = target.value ? 'SCHEDULED' : '';
  // Another trigger doesn't wait for the same thing.
  if ('emptiesTrigger' in target.dataset) for (const field of form.querySelectorAll('[name="triggerValue"]')) field.value = '';
  for (const row of form.querySelectorAll('[data-describes]')) if (row.dataset.describes === target.name) describe(row);
});

// A new option answers the same question as the others, and has a name.
form.addEventListener('kotbo:added', ({ target }) => {
  if (!target.matches('.event-option')) return;
  const options = [...target.parentElement.querySelectorAll(':scope > .event-option')];
  const mark = target.querySelector('input[type="radio"]');
  const others = options.filter((option) => option !== target);
  if (others.length) mark.name = others[0].querySelector('input[type="radio"]').name;
  target.querySelector('[name="text"]').value ||= `Option ${options.length}`;
});

// ── Questions read from a file ───────────────────────────────────────────────

const questions = form.querySelector('[data-questions]');

/** Adds a question to the page, with as many options as it has. */
function addQuestion({ text, options, correct }) {
  questions.querySelector('.section-card__actions [data-adds]').click();
  const row = [...questions.querySelectorAll(':scope > .section-card__body > [data-row]')].at(-1);
  row.querySelector('[name="text"]').value = text;
  const list = row.querySelector('.event-options');
  const rows = () => [...list.querySelectorAll(':scope > .event-option')];
  while (rows().length < options.length) list.querySelector('[data-adds]').click();
  for (const extra of rows().slice(options.length)) extra.remove();
  rows().forEach((option, at) => {
    option.querySelector('[name="text"]').value = options[at];
    option.querySelector('input[type="radio"]').checked = at === correct;
  });
}

/** `Question`, `Option 1`…, and the right answer as a letter or a number. */
function importCsv(text) {
  const lines = text.split(/\r?\n/).filter((line) => line.trim() !== '');
  if (lines.length < 2) return;
  const [header] = lines;
  const separator = header.includes('\t') ? '\t' : header.includes(';') ? ';' : ',';
  const columns = header.split(separator).map((column) => column.trim().toLowerCase());
  const questionAt = columns.findIndex((column) => column.includes('question'));
  const answerAt = columns.findIndex((column) => column.includes('réponse') || column.includes('reponse'));
  const optionsAt = columns.flatMap((column, at) => (column.startsWith('option') ? [at] : []));
  if (questionAt === -1 || answerAt === -1 || !optionsAt.length) return notices.error(questions.dataset.csvError);
  for (const line of lines.slice(1)) {
    const cells = line.split(separator).map((cell) => cell.trim());
    const options = optionsAt.map((at) => cells[at]).filter((option) => option !== undefined && option !== '');
    const answer = (cells[answerAt] || '').toUpperCase();
    const place = /^[A-Z]$/.test(answer) ? answer.charCodeAt(0) - 65 : parseInt(answer, 10) - 1;
    addQuestion({
      text: cells[questionAt] || questions.dataset.newQuestion,
      options: options.length ? options : ['Option 1', 'Option 2'],
      correct: Number.isNaN(place) ? 0 : Math.max(0, Math.min(place, options.length - 1)),
    });
  }
  questions.dispatchEvent(new Event('input', { bubbles: true }));
}

if (questions) {
  const file = questions.querySelector('[data-csv-file]');
  questions.querySelector('[data-imports-csv]').addEventListener('click', () => file.click());
  file.addEventListener('change', async () => {
    if (file.files[0]) importCsv(await file.files[0].text());
    file.value = '';
  });
}

showTeamHint();
followRows();
