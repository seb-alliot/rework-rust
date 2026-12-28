// The kinds of tickets in their list, and the questions asked after some answers only.
import { markdownOf } from 'kotbo/markdown';
import { drawPreview, welcome } from './previews.js';
import { fieldOf, fill, questionsOf, texts, value } from './shown.js';

const SERVER_QUOTAS = ['ticketQuotaOpenEnabled', 'ticketQuotaCooldownEnabled', 'ticketQuotaPeriodEnabled', 'ticketQuotaReopenEnabled'];

function pill(text, tone) {
  return Object.assign(document.createElement('span'), { className: `tkc-pill${tone ? ` tkc-pill--${tone}` : ''}`, textContent: text });
}

export function drawKind(row, at) {
  const label = fieldOf(row, 'label').value.trim();
  row.querySelector('[data-kind-label]').textContent = label || `Type #${at + 1}`;
  row.querySelector('[data-kind-title]').textContent = label || texts.modalTitle;
  const emoji = markdownOf(fieldOf(row, 'emoji').value || '📩');
  row.querySelector('[data-kind-emoji]').replaceChildren(...(emoji.firstChild?.childNodes ?? []));
  const mode = fieldOf(row, 'mode').value;
  const staff = fieldOf(row, 'staffRoleIds').selectedOptions.length;
  const hasForm = fieldOf(row, 'formEnabled').checked;
  const questions = questionsOf(row).length;
  const plural = new Intl.PluralRules(document.documentElement.lang).select(questions) === 'one' ? texts.formOne : texts.formMany;
  row.querySelector('[data-kind-pills]').replaceChildren(
    pill({ CHANNEL: texts.channel, DM: texts.dm, THREAD: texts.thread }[mode] ?? texts.globalMode, { CHANNEL: 'blue', DM: 'violet', THREAD: 'amber' }[mode]),
    pill(staff ? fill(texts.staffCount, { count: staff }) : texts.inheritedStaff, staff ? 'green' : ''),
    pill(hasForm ? fill(plural, { count: questions }) : texts.direct, hasForm ? 'blue' : ''),
  );
  // What the type inherits of the server.
  const effective = mode || value('ticketMode');
  for (const part of row.querySelectorAll('[data-effective-mode]')) {
    const isOff = part.dataset.effectiveMode !== effective;
    part.hidden = isOff;
    part.inert = isOff;
  }
  for (const option of row.querySelectorAll('option[data-inherits]')) option.textContent = fill(texts.inherit, { value: value(option.dataset.inherits) ? texts.enabled : texts.disabled });
  for (const input of row.querySelectorAll('input[data-inherits]')) input.placeholder = fill(texts.inherit, { value: value(input.dataset.inherits) });
  for (const input of row.querySelectorAll('[data-server-default]')) input.placeholder = value(input.dataset.serverDefault);
  for (const input of row.querySelectorAll('[data-follows]')) input.placeholder = fieldOf(row, input.dataset.follows).value;
  const hasQuota = SERVER_QUOTAS.some(value);
  row.querySelector('[data-quotas]').hidden = !hasQuota;
  row.querySelector('[data-no-quota]').hidden = hasQuota;
  row.querySelector('[data-question-count]').textContent = `${questions}/5`;
  row.querySelector('[data-no-questions]').hidden = questions > 0;
  drawPreview(row.querySelector('[data-preview="kind"]'), welcome(row));
}


export const inQuestion = (question, name) => question.querySelector(`[name$="_${name}"]`);
const choicesIn = (question) => inQuestion(question, 'choices').value.split(',').map((choice) => choice.trim()).filter(Boolean);
const LISTS = ['SELECT', 'RADIO'];

/** Offers `choices` in `select`, `[value, text]` each, without changing what is picked. */
function offer(select, choices) {
  const shown = [...select.options].map((option) => `${option.value}\n${option.text}`).join('\n');
  if (shown === choices.map(([wanted, text]) => `${wanted}\n${text}`).join('\n')) return;
  const picked = select.value;
  select.replaceChildren(...choices.map(([wanted, text]) => new Option(text, wanted, false, wanted === picked)));
}

/** Only an answer picked in a list asked before can decide of a question. */
export function drawConditions(row) {
  const before = [];
  for (const question of questionsOf(row)) {
    const style = inQuestion(question, 'style').value;
    const asked = inQuestion(question, 'showIfField');
    const answer = inQuestion(question, 'showIfValue');
    const other = before.find((each) => inQuestion(each, 'id').value === asked.value);
    // Without it, the question would never be asked again.
    if (asked.value && !other) asked.value = answer.value = '';
    offer(asked, [['', texts.always], ...before.map((each) => [inQuestion(each, 'id').value, fill(texts.whenAnswer, { question: inQuestion(each, 'label').value })])]);
    const choices = other ? choicesIn(other) : [];
    if (answer.value && !choices.includes(answer.value)) choices.push(answer.value);
    offer(answer, [['', texts.pickAnswer], ...choices.map((choice) => [choice, choice])]);
    question.querySelector('[data-condition]').hidden = !before.length || ![...LISTS, 'FILE'].includes(style);
    question.querySelector('[data-condition-answer]').hidden = !other;
    if (LISTS.includes(style)) before.push(question);
  }
}
