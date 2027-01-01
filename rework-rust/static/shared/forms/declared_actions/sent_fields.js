// What a form sends, as its HTML declares it:
//   <form data-body='{"read": true}'>          its fields are added to it
//   <form data-lists="…" data-numbers="…" data-nulls="…">
//                                              the fields sent as a list, as a
//                                              number, or as null when empty
//   <textarea data-lines>, <input data-json>   one item by line; the value read as JSON
//   <input data-number>                        its value sent as a number, or as null
//                                              when it is empty; in an item too
//   <input data-times="60">                    5 sent as 300
//   <select data-or-null>                      sent as null when it is empty
//   <input data-unsent>                        never sent: it only shows other fields
//   <input data-if-changed>                    not sent while it holds what the page
//                                              was opened with
//   <input name="embed.title">                 sent as {"embed": {"title": …}}
//   <fieldset data-item="rewards">             its fields are one object of the
//                                              list `rewards`; dots nest there too;
//                                              a disabled one is left out; one inside
//                                              another goes in a list of that one
//   <input data-field="mode" name="mode-2">    sent as `mode`: the radios of an item
//                                              need a name of their own
//   <input type="checkbox" data-listed>        its value is in the list of its name
//                                              when it is checked
//   <input type="datetime-local" data-instant="…">
//                                              filled with this instant, as it is where
//                                              the browser is
// `data-needs-one` and `data-needs-one-text`, on a form or a part of it: fields
// of which one at least is filled, and what to say when none is. A part that is
// turned off asks for nothing.

const linesOf = (text) => text.split('\n').map((line) => line.trim()).filter(Boolean);

const valueOf = (field) =>
  'json' in field.dataset ? JSON.parse(field.value)
    : 'lines' in field.dataset ? linesOf(field.value)
    : 'number' in field.dataset ? (field.value === '' ? null : Number(field.value))
    : field.dataset.times ? Number(field.value) * Number(field.dataset.times)
    : field.type === 'select-multiple' ? [...field.selectedOptions].map((option) => option.value)
    : 'orNull' in field.dataset ? field.value || null
    : field.type === 'checkbox' ? field.checked : field.value;

const nameOf = (field) => field.dataset.field ?? field.name;

function put(content, field) {
  const name = nameOf(field);
  if (!('listed' in field.dataset)) content[name] = valueOf(field);
  else if (field.checked || field.type === 'hidden') (content[name] ??= []).push(field.value);
  else content[name] ??= [];
}

const isAsOpened = (field) => (field.type === 'checkbox' ? field.checked === field.defaultChecked
  : field.options ? [...field.options].every((option) => option.selected === option.defaultSelected) : field.value === field.defaultValue);

const isFilled = (field) => (field.type === 'checkbox' ? field.checked : String(valueOf(field)).trim() !== '');

// Sent in a header, and renewed while the page is open: never an edit.
const TOKEN = 'csrf_token';

const sentFields = (form) => [...form.elements].filter((field) =>
  field.name && field.name !== TOKEN && !field.matches(':disabled') && !('unsent' in field.dataset) && !('ifChanged' in field.dataset && isAsOpened(field)) && (field.type !== 'radio' || field.checked));

/** What to say of the first group left empty, if any. */
export function whatIsMissing(element) {
  const form = element.form ?? element;
  const groups = [element, ...element.querySelectorAll('[data-needs-one]')];
  return groups.find((group) => {
    const { needsOne } = group.dataset;
    if (!needsOne || (group !== element && (group.matches(':disabled') || group.closest('[hidden]')))) return false;
    const names = needsOne.split(' ');
    return !sentFields(form).some((field) => names.includes(field.name) && isFilled(field));
  })?.dataset.needsOneText;
}

/** `{"embed.title": "…"}` as `{"embed": {"title": "…"}}`. */
function nested(body) {
  const whole = {};
  for (const [name, value] of Object.entries(body)) {
    const path = name.split('.');
    // A name must never reach what every object is made from.
    if (path.some((key) => ['__proto__', 'constructor', 'prototype'].includes(key))) continue;
    const last = path.pop();
    path.reduce((part, key) => (part[key] ??= {}), whole)[last] = value;
  }
  return whole;
}

/** What `form` sends. */
export function bodyOf(form) {
  const body = JSON.parse(form.dataset.body ?? '{}');
  const fields = [];
  // Each one goes after those `data-body` already has.
  const items = new Map([...form.querySelectorAll('[data-item]:not(:disabled)')].map((item) => [item, {}]));
  for (const field of sentFields(form)) {
    const item = field.closest('[data-item]');
    if (item) put(items.get(item), field);
    else fields.push(field);
  }
  for (const [item, content] of items) items.set(item, nested(content));
  for (const [item, content] of items) {
    const around = items.get(item.parentElement.closest('[data-item]')) ?? body;
    (around[item.dataset.item] ??= []).push(content);
  }
  for (const field of fields) put(body, field);
  const named = (kind) => form.dataset[kind]?.split(' ') ?? [];
  for (const name of named('lists')) {
    body[name] = fields.filter((field) => field.name === name && (field.type !== 'checkbox' || field.checked)).map((field) => ('number' in field.dataset ? Number(field.value) : field.value.trim())).filter((value) => value !== '');
  }
  for (const name of named('numbers')) body[name] = Number(body[name]);
  for (const name of named('nulls')) body[name] ||= null;
  return nested(body);
}

/** The dates and times of `within`, where the browser is. One with none stays empty. */
export function fillInstants(within) {
  for (const field of within.querySelectorAll('[data-instant]:not([data-instant=""])')) {
    const date = new Date(field.dataset.instant);
    // These fields hold the browser's own time, with no zone.
    const local = new Date(date - date.getTimezoneOffset() * 60_000).toISOString();
    field.value = field.defaultValue = local.slice(0, field.type === 'date' ? 10 : 16);
  }
}
