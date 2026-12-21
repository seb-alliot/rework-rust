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
// instant is written as a date. `!merge.ok`: when it hasn't; `result=disabled`:
// when it is that.
// `data-offers` and `data-offers-text`: a field of the answer, to copy.
// `data-tells-why`: a refusal is explained with the server's own words, or with
// those `data-reasons='{"code_taken": "…"}'` around it gives for its code.
// `data-confirms`: a question to answer first.
// `data-goes-to`: the address to open after, `{event.id}` read in the answer.
// The page reloads after a write: what it shows comes from the server.
//   <form data-lists="…" data-numbers="…" data-nulls="…">
//                                              the fields sent as a list, as a
//                                              number, or as null when empty
//   <form data-splits="…">                     the fields sent as a list, one item
//                                              by line
//   <textarea data-lines>, <input data-json>   the same for one field, in an item
//                                              too; the field's value read as JSON
//   <input data-number>                        its value sent as a number, or as null
//                                              when it is empty; in an item too
//   <input data-percent>                       30 sent as 0.3
//   <input type="date" data-sent-at="23:59:59">  sent as the instant of that time of
//                                              the day, where the browser is
//   <input data-unsent>                       never sent: it only shows other fields
//   <form data-omits="…">                      the fields not sent when empty
//   <input data-if-changed>                    not sent while it holds what the page
//                                              was opened with
//   <form data-instants="…">                   the dates and times sent as an
//                                              instant, read where the browser is;
//                                              the field's `data-instant` fills it
//   <form data-zone="Europe/Paris">            those of `data-instants` are read there
//                                              instead, or in the zone its field
//                                              `timezone` holds
//   <input name="embed.title">                 sent as {"embed": {"title": …}}
//   <fieldset data-item="rewards">             its fields are one object of the
//                                              list `rewards`; dots nest there too;
//                                              a disabled one is left out
//   <form data-wraps="theme">                  sends its fields as {"theme": {…}}
//   <fieldset data-also-writes="PUT /api/…">  a part of a form with its own address:
//                                              written after the form, once it was
//                                              edited; `data-body` and the lists of
//                                              names above work on it too
//   <form data-guards>                         asks before its edits are lost
//   <button data-sends-form>                   sends the fields of its form too, which
//                                              `formnovalidate` doesn't check
// `data-stays`: the page doesn't reload, its edits stay.
// `data-stopped`: a script may send the write several times, by changing the
// `bodies` of its event `kotbo:write`; what to say when one is refused after
// others went through, `{done}` being how many.
//   <form data-submits-on-change>              filters, applied as they are picked
import { send } from 'kotbo/send';
import { instantIn } from 'kotbo/zoned-time';

const write = (declared, body) => send(...declared.split(' ', 2), body);

// A field of a list is that of each of its items: `sample.name`.
const read = (answer, path) => path?.split('.').reduce((value, key) =>
  (Array.isArray(value) ? value.map((item) => item[key]).join(', ') : value?.[key]), answer);
function holds(answer, asked) {
  if (asked.startsWith('!')) return !read(answer, asked.slice(1));
  const [field, value] = asked.split('=');
  return value === undefined ? read(answer, field) : read(answer, field) === value;
}
const readable = (value) => (/^\d{4}-\d\d-\d\dT/.test(value) ? new Date(value).toLocaleString(document.documentElement.lang) : String(value));
const filled = (text, answer, written = readable) =>
  text.replace(/\{([\w.]+)\}/g, (_, path) => written(read(answer, path) ?? ''));

async function run(element, body) {
  const { writes, then, thenBody, saysIf, says, warnsIf, warning, confirms, goesTo, tellsWhy, stays, offers, offersText, stopped } = element.dataset;
  const missing = whatIsMissing(element);
  if (missing) return alert(missing);
  if (confirms && !confirm(confirms)) return;
  const buttons = element.matches('form') ? [...element.elements].filter(({ localName }) => localName === 'button') : [element];
  for (const button of buttons) button.disabled = true;
  const event = new CustomEvent('kotbo:write', { detail: { bodies: [body] } });
  element.dispatchEvent(event);
  let done = 0;
  try {
    let answer;
    for (const one of event.detail.bodies) {
      answer = await write(writes, one);
      done += 1;
    }
    for (const part of editedParts(element)) {
      await write(part.dataset.alsoWrites, bodyOf(part));
      opened.set(part, writtenIn(part));
    }
    if (then) await write(then, JSON.parse(thenBody));
    const said = [[saysIf, says], [warnsIf, warning]].filter(([field, text]) => text && (!field || holds(answer, field)));
    if (said.length) alert(said.map(([, text]) => filled(text, answer)).join('\n\n'));
    if (offers && read(answer, offers)) prompt(offersText, read(answer, offers));
    if (element.matches('form')) saved.set(element, contentOf(element));
    if (goesTo) location.assign(filled(goesTo, answer, encodeURIComponent));
    else if (stays === undefined) location.reload();
    else for (const button of buttons) button.disabled = false;
  } catch ({ reason }) {
    for (const button of buttons) button.disabled = false;
    if (stopped && done) {
      alert(stopped.replace('{done}', done));
      if (goesTo) location.assign(goesTo);
      else location.reload();
      return;
    }
    const known = JSON.parse(element.closest('[data-reasons]')?.dataset.reasons ?? '{}')[reason];
    alert(known || (tellsWhy !== undefined && typeof reason === 'string' && reason) || document.body.dataset.saveFailed);
  }
}

const linesOf = (text) => text.split('\n').map((line) => line.trim()).filter(Boolean);

const valueOf = (field) =>
  'json' in field.dataset ? JSON.parse(field.value)
    : 'lines' in field.dataset ? linesOf(field.value)
    : 'number' in field.dataset ? (field.value === '' ? null : Number(field.value))
    : 'percent' in field.dataset ? Number(field.value) / 100
    : field.dataset.sentAt && field.value ? new Date(`${field.value}T${field.dataset.sentAt}`).toISOString()
    : field.type === 'select-multiple' ? [...field.selectedOptions].map((option) => option.value)
    : field.type === 'checkbox' ? field.checked : field.value;

const isFilled = (field) => (field.type === 'checkbox' ? field.checked : String(valueOf(field)).trim() !== '');

// A part with its own address isn't sent with its form.
const belongsTo = (form, element) => [null, form].includes(element.closest('[data-also-writes]'));

const sentFields = (form) => [...form.elements].filter((field) =>
  field.name && belongsTo(form, field) && !field.matches(':disabled') && !('unsent' in field.dataset) && !('ifChanged' in field.dataset && field.value === field.defaultValue) && (field.type !== 'radio' || field.checked));

/** What to say of the first group left empty, if any. */
function whatIsMissing(element) {
  const form = element.form ?? element;
  const groups = [element, ...element.querySelectorAll('[data-needs-one]')];
  return groups.find((group) => {
    const { needsOne } = group.dataset;
    if (!needsOne || (group !== element && group.matches(':disabled'))) return false;
    const names = needsOne.split(' ');
    return !sentFields(form).some((field) => names.includes(field.name) && isFilled(field));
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
  // Each one goes after those `data-body` already has.
  const items = new Map([...form.querySelectorAll('[data-item]:not(:disabled)')].filter((item) => belongsTo(form, item)).map((item) => [item, {}]));
  for (const field of sentFields(form)) {
    const item = field.closest('[data-item]');
    if (item) items.get(item)[field.name] = valueOf(field);
    else fields.push(field);
  }
  for (const [{ dataset }, content] of items) (body[dataset.item] ??= []).push(nested(content));
  for (const field of fields) body[field.name] = valueOf(field);
  const named = (kind) => form.dataset[kind]?.split(' ') ?? [];
  for (const name of named('lists')) {
    body[name] = fields.filter((field) => field.name === name && (field.type !== 'checkbox' || field.checked)).map((field) => ('number' in field.dataset ? Number(field.value) : field.value.trim())).filter((value) => value !== '');
  }
  for (const name of named('splits')) body[name] = linesOf(body[name]);
  for (const name of named('numbers')) body[name] = Number(body[name]);
  for (const name of named('instants')) if (body[name]) body[name] = instantIn(form.elements.timezone?.value || form.dataset.zone, body[name]).toISOString();
  for (const name of named('nulls')) body[name] ||= null;
  for (const name of named('omits')) if (!body[name]) delete body[name];
  return form.dataset.wraps ? { [form.dataset.wraps]: nested(body) } : nested(body);
}

for (const field of document.querySelectorAll('[data-instant]')) {
  const date = new Date(field.dataset.instant);
  // These fields hold the browser's own time, with no zone.
  const local = new Date(date - date.getTimezoneOffset() * 60_000).toISOString();
  field.value = field.defaultValue = local.slice(0, field.type === 'date' ? 10 : 16);
}

const writtenIn = (part) => JSON.stringify(bodyOf(part));
const partsOf = (element) => (element.matches('form') ? [...element.querySelectorAll('[data-also-writes]:not(:disabled)')] : []);
const contentOf = (form) => [form, ...partsOf(form)].map(writtenIn).join('\n');
const opened = new Map([...document.querySelectorAll('[data-also-writes]')].map((part) => [part, writtenIn(part)]));
const editedParts = (element) => partsOf(element).filter((part) => writtenIn(part) !== opened.get(part));
const saved = new Map([...document.querySelectorAll('form[data-guards]')].map((form) => [form, contentOf(form)]));
addEventListener('beforeunload', (event) => {
  for (const [form, content] of saved) if (contentOf(form) !== content) event.preventDefault();
});

document.addEventListener('click', ({ target }) => {
  const button = target.closest('button[data-writes]');
  if (!button || (button.dataset.sendsForm !== undefined && !button.formNoValidate && !button.form.reportValidity())) return;
  run(button, button.dataset.sendsForm === undefined ? JSON.parse(button.dataset.body ?? '{}') : bodyOf(button.form));
});
document.addEventListener('submit', (event) => {
  if (!event.target.matches('form[data-writes]')) return;
  event.preventDefault();
  run(event.target, bodyOf(event.target));
});
document.addEventListener('change', ({ target }) => target.closest('[data-submits-on-change]')?.requestSubmit());
