// The questions of `components/public/question.html`: what is answered, what is missing,
// and the hidden form that sends it (`components/public/answers_form.html`).
import { reasonIn } from '../server/refused_reason.js';

export const questionsIn = (part) => [...part.querySelectorAll('[data-question]')];

function rowsOf(boxes, isMulti) {
  const rows = {};
  for (const { checked, value, dataset: { row } } of boxes) {
    if (!checked) continue;
    if (isMulti) (rows[row] ??= []).push(value);
    else rows[row] = value;
  }
  return Object.keys(rows).length ? rows : undefined;
}

/** A text, the texts picked, or for a grid its rows' picks; nothing without an answer. */
export function answerOf(question) {
  const { kind } = question.dataset;
  const fields = [...question.querySelectorAll('input, select, textarea')];
  if (kind.endsWith('_grid')) return rowsOf(fields, kind === 'checkbox_grid');
  if (kind === 'checkboxes') {
    const picked = fields.filter(({ checked }) => checked).map(({ value }) => value);
    return picked.length ? picked : undefined;
  }
  const field = fields[0]?.type === 'radio' ? fields.find(({ checked }) => checked) : fields[0];
  return field?.value || undefined;
}

/** The answers in `part`, by the id of their question. */
export const answersIn = (part) => Object.fromEntries(
  questionsIn(part).map((question) => [question.dataset.question, answerOf(question)]).filter(([, answer]) => answer !== undefined),
);

/** Writes `answers` in the questions of `part` that have the same ids. */
export function answerWith(part, answers) {
  for (const question of questionsIn(part)) {
    const answer = answers[question.dataset.question];
    if (answer === undefined) continue;
    for (const field of question.querySelectorAll('input, select, textarea')) {
      if (field.type === 'radio' || field.type === 'checkbox') field.checked = [answer].flat().includes(field.value);
      else field.value = answer;
    }
  }
}

/** Tells `why` the answer isn't right, under its question; nothing once it is. */
export function mark(question, why = '') {
  const error = question.querySelector('.pf-error');
  question.classList.toggle('pf-field--wrong', Boolean(why));
  error.textContent = why;
  error.hidden = !why;
  // Several boxes have none: their group is told by its error alone.
  const field = question.querySelector('.pf-input');
  if (why) field?.setAttribute('aria-invalid', 'true');
  else field?.removeAttribute('aria-invalid');
}

/** Puts the focus in the first of `questions` whose answer was marked wrong. */
export function focusFirstWrong(questions) {
  questions.find((question) => question.matches('.pf-field--wrong'))?.querySelector('input, select, textarea')?.focus();
}

/**
 * Sends `values`, by name of field, each in JSON unless it is a text. `button` waits
 * meanwhile, as `said` tells; `refuse` is told why it didn't go through.
 */
export function sendAnswers(form, values, { button, said, refuse }) {
  const label = button.textContent;
  for (const [name, value] of Object.entries(values)) form.elements[name].value = typeof value === 'string' ? value : JSON.stringify(value);
  refuse('');
  button.disabled = true;
  button.textContent = said.sending;
  const over = new AbortController();
  form.addEventListener('htmx:afterRequest', ({ detail: { successful, xhr } }) => {
    over.abort();
    button.disabled = false;
    button.textContent = label;
    if (successful) scrollTo({ top: 0, behavior: 'smooth' });
    else refuse(xhr.status ? reasonIn(xhr) || said.failed : said.unreachable);
  }, { signal: over.signal });
  form.requestSubmit();
}
