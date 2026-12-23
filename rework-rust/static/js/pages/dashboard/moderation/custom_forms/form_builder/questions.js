// A question of a form under edit: drawn from `#form-question`, written back in
// the question itself. `words` are the texts of the page, `sections` those of
// the form.
import { numbered } from 'kotbo/form-preview';

const template = document.getElementById('form-question').content;

/** Leaves of `part` what is for a question of this kind. */
export function keepFor(part, type) {
  for (const one of part.querySelectorAll('[data-for]')) if (!one.dataset.for.split(' ').includes(type)) one.remove();
}

const read = (question, key) => key.split('.').reduce((value, name) => value?.[name], question);

function put(question, key, value) {
  const [name, within] = key.split('.');
  if (!within) question[name] = value;
  else question[name] = { ...question[name], [within]: value };
  // An emptied number is no limit, not 0.
  if (value !== undefined) return;
  if (within) delete question[name][within];
  else delete question[name];
}

const rowsOf = (card, name) => card.querySelector(`[data-list="${name}"]`);

function addRows(card, name, rows, fill) {
  const list = rowsOf(card, name);
  const row = card.querySelector(`[data-row-of="${name}"]`);
  list.replaceChildren(...rows.map((one, at) => {
    const fresh = row.content.firstElementChild.cloneNode(true);
    fill(fresh, one, at);
    return fresh;
  }));
}

function named(name, word, words) {
  return (row, one, at) => {
    const field = row.querySelector('input');
    field.value = name ? one[name] : one;
    field.placeholder = field.ariaLabel = numbered(words[word], at);
  };
}

const optionOf = (value, label, picked) => new Option(label, value, picked, picked);

/** Fills the lists of `card`, and what is shown of its numbers. */
export function drawParts(card, question, { sections, words }) {
  if (rowsOf(card, 'options')) {
    addRows(card, 'options', question.options ?? [], named('', 'fb_option_default', words));
    if (question.type === 'dropdown') [...rowsOf(card, 'options').children].forEach((row, at) => { row.firstElementChild.textContent = `${at + 1}.`; });
  }
  if (rowsOf(card, 'rows')) {
    addRows(card, 'rows', question.rows ?? [], named('label', 'fb_row_default', words));
    addRows(card, 'columns', question.columns ?? [], named('label', 'fb_col_default', words));
  }
  if (rowsOf(card, 'logic')) {
    card.querySelector('.form-rules').hidden = sections.length < 2;
    addRows(card, 'logic', question.logic ?? [], (row, rule) => {
      const [value, target] = row.querySelectorAll('select');
      value.append(...(question.options ?? []).map((option) => optionOf(option, option, false)));
      value.value = rule.value;
      target.append(...sections.map((section, at) => optionOf(at, section.title || numbered(words.fb_section_default_title, at), at === rule.targetSectionIndex)));
    });
  }
  drawShown(card, question);
}

function drawShown(card, question) {
  const sample = card.querySelector('[data-sample]');
  if (sample) sample.textContent = question.placeholder || sample.dataset.sample;
  for (const shown of card.querySelectorAll('[data-shows]')) shown.textContent = question[shown.dataset.shows] ?? (shown.dataset.shows === 'scaleMin' ? 1 : 5);
}

export function drawQuestion(question, context) {
  const card = template.firstElementChild.cloneNode(true);
  card.dataset.question = question.id;
  card.classList.add(`is-${question.type}`);
  if (question.type === 'section_header') card.querySelector('[data-for-questions]').remove();
  keepFor(card, question.type);
  for (const field of card.querySelectorAll('[data-key]')) {
    const value = read(question, field.dataset.key);
    if (field.type === 'checkbox') field.checked = Boolean(value);
    else field.value = value ?? ({ scaleMin: 1, scaleMax: 5 }[field.dataset.key] ?? '');
  }
  drawParts(card, question, context);
  return card;
}

const placeIn = (field) => [...field.closest('ul').children].indexOf(field.closest('li'));

/** Keeps in `question` what was just written in `field`, of its card. */
export function writeIn(question, field, card) {
  const { key, rule } = field.dataset;
  const list = field.closest('[data-list]')?.dataset.list;
  if (key) {
    put(question, key, field.type === 'checkbox' ? field.checked
      : field.type !== 'number' ? field.value
      : field.value === '' ? undefined : Number(field.value));
    drawShown(card, question);
  } else if (rule) {
    question.logic[placeIn(field)][rule] = rule === 'value' ? field.value : Number(field.value);
  } else if (list === 'options') {
    const at = placeIn(field);
    const before = question.options[at];
    question.options[at] = field.value;
    // The rules on this answer follow its new name.
    for (const one of question.logic ?? []) if (one.value === before) one.value = field.value;
    [...rowsOf(card, 'logic')?.children ?? []].forEach((row, index) => {
      const select = row.querySelector('select');
      Object.assign(select.options[at], { text: field.value, value: field.value });
      select.value = question.logic[index].value;
    });
  } else if (list) {
    question[list][placeIn(field)].label = field.value;
  }
}

/** Adds to a question, or takes away from it. */
export function changeIn(question, does, button, { uid, words }) {
  const next = (word, list) => numbered(words[word], list.length);
  const { options, rows, columns, logic = [] } = question;
  const at = button.closest('li') && placeIn(button);
  if (does === 'add-option') question.options = [...options ?? [], next('fb_option_default', options ?? [])];
  else if (does === 'remove-option') options.splice(at, 1);
  else if (does === 'add-row') question.rows = [...rows ?? [], { id: uid(), label: next('fb_row_default', rows ?? []) }];
  else if (does === 'add-column') question.columns = [...columns ?? [], { id: uid(), label: next('fb_col_default', columns ?? []) }];
  // The answer shown is the one kept.
  else if (does === 'add-rule') question.logic = [...logic, { fieldId: question.id, value: options?.[0] ?? '', action: 'go_to_section', targetSectionIndex: 0 }];
  else if (does === 'remove-rule') logic.splice(at, 1);
  else return false;
  return true;
}
