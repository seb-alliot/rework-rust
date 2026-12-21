// What a page writes, declared in its HTML:
//   <button data-writes="PATCH /api/…" data-body='{"read": true}'>
//   <form data-writes="PUT /api/…">            its fields are the body, added to
//                                              `data-body`, if any
// `data-needs-one` and `data-needs-one-text`, on a form or a part of it: fields
// of which one at least is filled, and what to say when none is. A part that is
// turned off asks for nothing.
// `data-then` and `data-then-body`: a second write, once the first went through.
// `data-says-if` and `data-says`, `data-warns-if` and `data-warning`: what to
// say when the answer has that field, `{merge.moved}` being read in it; an
// instant is written as a date.
// `data-tells-why`: a refusal is explained with the server's own words.
// `data-confirms`: a question to answer first.
// `data-goes-to`: the address to open after, `{event.id}` read in the answer.
// The page reloads after a write: what it shows comes from the server.
//   <form data-lists="…" data-numbers="…" data-nulls="…">
//                                              the fields sent as a list, as a
//                                              number, or as null when empty
//   <form data-omits="…">                      the fields not sent when empty
//   <form data-instants="…">                   the dates and times sent as an
//                                              instant, read where the browser is;
//                                              the field's `data-instant` fills it
//   <input name="embed.title">                 sent as {"embed": {"title": …}}
//   <fieldset data-item="rewards">             its fields are one object of the
//                                              list `rewards`
//   <form data-wraps="theme">                  sends its fields as {"theme": {…}}
//   <form data-guards>                         asks before its edits are lost
//   <button data-sends-form>                   sends the fields of its form too
// `data-stays`: the page doesn't reload, its edits stay.
//   <form data-submits-on-change>              filters, applied as they are picked
import { send } from 'kotbo/send';

const write = (declared, body) => send(...declared.split(' ', 2), body);

const read = (answer, path) => path?.split('.').reduce((value, key) => value?.[key], answer);
const readable = (value) => (/^\d{4}-\d\d-\d\dT/.test(value) ? new Date(value).toLocaleString(document.documentElement.lang) : String(value));
const filled = (text, answer, written = readable) =>
  text.replace(/\{([\w.]+)\}/g, (_, path) => written(read(answer, path) ?? ''));

async function run(element, body) {
  const { writes, then, thenBody, saysIf, says, warnsIf, warning, confirms, goesTo, tellsWhy, stays } = element.dataset;
  const missing = whatIsMissing(element);
  if (missing) return alert(missing);
  if (confirms && !confirm(confirms)) return;
  const buttons = element.matches('form') ? [...element.elements].filter(({ localName }) => localName === 'button') : [element];
  for (const button of buttons) button.disabled = true;
  try {
    const answer = await write(writes, body);
    if (then) await write(then, JSON.parse(thenBody));
    const said = [[saysIf, says], [warnsIf, warning]].filter(([field, text]) => text && (!field || read(answer, field)));
    if (said.length) alert(said.map(([, text]) => filled(text, answer)).join('\n\n'));
    if (element.matches('form')) saved.set(element, contentOf(element));
    if (goesTo) location.assign(filled(goesTo, answer, encodeURIComponent));
    else if (stays === undefined) location.reload();
    else for (const button of buttons) button.disabled = false;
  } catch ({ reason }) {
    for (const button of buttons) button.disabled = false;
    alert((tellsWhy !== undefined && typeof reason === 'string' && reason) || document.body.dataset.saveFailed);
  }
}

const valueOf = (field) =>
  field.type === 'select-multiple' ? [...field.selectedOptions].map((option) => option.value)
    : field.type === 'checkbox' ? field.checked : field.value;

const sentFields = (form) => [...form.elements].filter((field) =>
  field.name && !field.matches(':disabled') && (field.type !== 'radio' || field.checked));

/** What to say of the first group left empty, if any. */
function whatIsMissing(element) {
  const form = element.form ?? element;
  const groups = [element, ...element.querySelectorAll('[data-needs-one]')];
  return groups.find(({ dataset, disabled }) => {
    if (!dataset.needsOne || disabled) return false;
    const names = dataset.needsOne.split(' ');
    return !sentFields(form).some((field) => names.includes(field.name) && valueOf(field).length > 0 && String(valueOf(field)).trim());
  })?.dataset.needsOneText;
}

/** `{"embed.title": "…"}` as `{"embed": {"title": "…"}}`. */
function nested(body) {
  const whole = {};
  for (const [name, value] of Object.entries(body)) {
    const path = name.split('.');
    const last = path.pop();
    path.reduce((part, key) => (part[key] ??= {}), whole)[last] = value;
  }
  return whole;
}

function bodyOf(form) {
  const body = JSON.parse(form.dataset.body ?? '{}');
  const fields = [];
  for (const item of form.querySelectorAll('[data-item]')) (body[item.dataset.item] ??= []).push({});
  for (const field of sentFields(form)) {
    const item = field.closest('[data-item]');
    if (!item) fields.push(field);
    else {
      const items = [...form.querySelectorAll(`[data-item="${item.dataset.item}"]`)];
      body[item.dataset.item][items.indexOf(item)][field.name] = valueOf(field);
    }
  }
  for (const field of fields) body[field.name] = valueOf(field);
  const named = (kind) => form.dataset[kind]?.split(' ') ?? [];
  for (const name of named('lists')) {
    body[name] = fields.filter((field) => field.name === name && (field.type !== 'checkbox' || field.checked)).map((field) => field.value.trim()).filter(Boolean);
  }
  for (const name of named('numbers')) body[name] = Number(body[name]);
  for (const name of named('instants')) if (body[name]) body[name] = new Date(body[name]).toISOString();
  for (const name of named('nulls')) body[name] ||= null;
  for (const name of named('omits')) if (!body[name]) delete body[name];
  return form.dataset.wraps ? { [form.dataset.wraps]: nested(body) } : nested(body);
}

for (const field of document.querySelectorAll('[data-instant]')) {
  const date = new Date(field.dataset.instant);
  // `datetime-local` holds the browser's own time, with no zone.
  field.value = new Date(date - date.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
}

const contentOf = (form) => JSON.stringify(bodyOf(form));
const saved = new Map([...document.querySelectorAll('form[data-guards]')].map((form) => [form, contentOf(form)]));
addEventListener('beforeunload', (event) => {
  for (const [form, content] of saved) if (contentOf(form) !== content) event.preventDefault();
});

document.addEventListener('click', ({ target }) => {
  const button = target.closest('button[data-writes]');
  if (!button || (button.dataset.sendsForm !== undefined && !button.form.reportValidity())) return;
  run(button, button.dataset.sendsForm === undefined ? JSON.parse(button.dataset.body ?? '{}') : bodyOf(button.form));
});
document.addEventListener('submit', (event) => {
  if (!event.target.matches('form[data-writes]')) return;
  event.preventDefault();
  run(event.target, bodyOf(event.target));
});
document.addEventListener('change', ({ target }) => target.closest('[data-submits-on-change]')?.requestSubmit());
