// What a page writes, declared in its HTML:
//   <button data-writes="PATCH /api/…" data-body='{"read": true}'>
//   <form data-writes="PUT /api/…">            its fields are the body, added to
//                                              `data-body`, if any
// `data-needs-one` and `data-needs-one-text`, on a form or a part of it: fields
// of which one at least is filled, and what to say when none is. A part that is
// turned off asks for nothing.
// `data-then` and `data-then-body`: a second write, once the first went through;
// `{item.id}` is read in the first answer.
// `data-says-if` and `data-says`, `data-warns-if` and `data-warning`: what to
// say when the answer has that field, `{merge.moved}` being read in it; an
// instant is written as a date. `!merge.ok`: when it hasn't; `result=disabled`:
// when it is that. The first is said as done, the second as `data-warning-tone`
// asks: `warning` when it doesn't, else `success`, `error` or `info`.
// `data-offers` and `data-offers-text`: a field of the answer, to copy.
// `data-tells-why`: a refusal is explained with the server's own words, or with
// those `data-reasons='{"code_taken": "…"}'` around it gives for its code, where
// `{detail}` is read in the `params` of the answer, or in its own `detail`.
// `data-notices='{"code": "…"}'`, around it too: what to say of the `notices` of the
// answer, when it was saved but not quite as asked.
// `data-confirms`: a question to answer first, as `asks` of `notices.js` reads it; with
// `data-confirms-word`, by writing that word. `data-confirms-label`: what its button says.
// `data-confirms-tone`: `warning` or `danger`, which a `DELETE` is by itself.
// `data-goes-to`: the address to open after, `{event.id}` read in the answer.
// The page is read again after a write: what it shows comes from the server.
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
//   <input data-times="60">                    5 sent as 300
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
//                                              a disabled one is left out; one inside
//                                              another goes in a list of that one
//   <input data-field="mode" name="mode-2">    sent as `mode`: the radios of an item
//                                              need a name of their own
//   <input type="checkbox" data-listed>        its value is in the list of its name
//                                              when it is checked
//   <select data-or-null>                      sent as null when it is empty
//   <form data-wraps="theme">                  sends its fields as {"theme": {…}}
//   <fieldset data-also-writes="PUT /api/…">  a part of a form with its own address:
//                                              written after the form, once it was
//                                              edited; `data-body` and the lists of
//                                              names above work on it too
//   <form data-guards>                         asks before its edits are lost
//   <form data-guards data-keeps>              its edits stay when its part is drawn
//                                              again (`swapped_forms.js`); `quietly`:
//                                              nothing is asked when the page is left
//   <span data-shown-edited hidden>, <button data-needs-edits>, <button data-needs-saved>
//                                              in it: shown, or turned on, while it
//                                              has edits, or while it has none; with
//                                              `data-is-new` on it, it always has; with
//                                              `data-has-rows`, there is something to save
//                                              besides its edits
//   <div data-part-of="ID">                    the same for those that belong to the form
//                                              of this id without being in it
//   <button data-reverts>                      forgets them: the page reloads
//   <button data-sends-form>                   sends the fields of its form too, which
//                                              `formnovalidate` doesn't check;
//                                              `data-body` is added to them, and
//                                              `data-empties` empties a field first,
//                                              of its item or of the form
// `data-stays`: the page doesn't reload, its edits stay.
// `data-undo`, on a button: a text shown for a moment, in which the write can be
// cancelled before it goes out.
// Before the page reloads or moves on, `kotbo:written` is sent from the button or
// the form, with the `answer`: a script that shows the change itself prevents it.
// `data-stopped`: a script may send the write several times, by changing the
// `bodies` of its event `kotbo:write`; what to say when one is refused after
// others went through, `{done}` being how many.
//   <form data-submits-on-change>              filters, applied as they are picked; its
//                                              fields may be elsewhere (`form="…"`)
import { asks, notices, offer } from 'kotbo/notices';
import { visitSignal } from 'kotbo/page';
import { send } from 'kotbo/send';
import { openAgain, openPage } from 'kotbo/show';
import { runLater } from 'kotbo/undo';
import { instantIn } from 'kotbo/zoned-time';

// What the server says of a write takes longer to read.
const NOTICES_TIME = 12_000;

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

const noticed = (answer, texts) => (answer?.notices ?? []).filter(({ code }) => texts[code]).map(({ code, params }) => filled(texts[code], params ?? {}));

async function run(element, body) {
  const { writes, then, thenBody, saysIf, says, warnsIf, warning, warningTone = 'warning', confirms, confirmsWord, confirmsLabel, confirmsTone, goesTo, tellsWhy, stays, offers, offersText, stopped } = element.dataset;
  const missing = whatIsMissing(element);
  if (missing) return notices.error(missing);
  const tone = confirmsTone || (writes.startsWith('DELETE ') ? 'danger' : undefined);
  if (confirms && !await asks(confirms, { confirmLabel: confirmsLabel, tone, word: confirmsWord })) return;
  const buttons = element.matches('form') ? [...element.elements].filter(({ localName }) => localName === 'button') : [element];
  for (const button of buttons) button.disabled = true;
  const event = new CustomEvent('kotbo:write', { detail: { bodies: [body] } });
  element.dispatchEvent(event);
  const page = visitSignal();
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
    if (then) await write(filled(then, answer, encodeURIComponent), JSON.parse(thenBody ?? '{}'));
    for (const [field, text, tone] of [[saysIf, says, 'success'], [warnsIf, warning, warningTone]]) {
      if (text && (!field || holds(answer, field))) notices[tone](filled(text, answer));
    }
    const known = JSON.parse(element.closest('[data-notices]')?.dataset.notices ?? '{}');
    for (const text of noticed(answer, known)) notices.info(text, { time: NOTICES_TIME });
    if (offers && read(answer, offers)) await offer(offersText, read(answer, offers));
    const form = element.matches('form') ? element : element.dataset.sendsForm !== undefined && stays === undefined && element.form;
    if (form && (form === element || saved.has(form))) saved.set(form, contentOf(form));
    const next = goesTo && filled(goesTo, answer, encodeURIComponent);
    // Its bubble may have been closed or filled again meanwhile.
    const isShown = isLeaving || page.aborted || !(element.isConnected ? element : document).dispatchEvent(new CustomEvent('kotbo:written', { bubbles: true, cancelable: true, detail: { goesTo: next, answer } }));
    if (!isShown && next) openPage(next);
    else if (!isShown && stays === undefined) openAgain();
    else {
      for (const button of buttons) button.disabled = false;
      if (form) showEdits(form);
    }
  } catch ({ reason, code, params }) {
    for (const button of buttons) button.disabled = false;
    showEdits(element.form ?? element);
    if (stopped && done) {
      notices.error(stopped.replace('{done}', done));
      if (page.aborted) return;
      if (goesTo) openPage(goesTo);
      else openAgain();
      return;
    }
    const reasons = JSON.parse(element.closest('[data-reasons]')?.dataset.reasons ?? '{}');
    const known = reasons[code] ?? reasons[reason];
    notices.error((known && params ? filled(known, params) : known) || (tellsWhy !== undefined && typeof reason === 'string' && reason) || document.body.dataset.saveFailed);
  }
}

// A write still going out when the page is left must not call it back.
let isLeaving = false;
addEventListener('beforeunload', () => {
  isLeaving = true;
  // The member may choose to stay.
  setTimeout(() => { isLeaving = false; }, 3000);
});
document.addEventListener('kotbo:shown', () => { isLeaving = false; });

function later(button, body) {
  runLater({
    text: button.dataset.undo,
    apply: () => button.setAttribute('aria-busy', 'true'),
    commit: () => {
      button.removeAttribute('aria-busy');
      return run(button, body);
    },
    revert: () => button.removeAttribute('aria-busy'),
  });
}

const linesOf = (text) => text.split('\n').map((line) => line.trim()).filter(Boolean);

const valueOf = (field) =>
  'json' in field.dataset ? JSON.parse(field.value)
    : 'lines' in field.dataset ? linesOf(field.value)
    : 'number' in field.dataset ? (field.value === '' ? null : Number(field.value))
    : 'percent' in field.dataset ? Number(field.value) / 100
    : field.dataset.times ? Number(field.value) * Number(field.dataset.times)
    : field.dataset.sentAt && field.value ? new Date(`${field.value}T${field.dataset.sentAt}`).toISOString()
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

// A part with its own address isn't sent with its form.
const belongsTo = (form, element) => [null, form].includes(element.closest('[data-also-writes]'));

// Sent in a header, and renewed while the page is open: never an edit.
const TOKEN = 'csrf_token';

const sentFields = (form) => [...form.elements].filter((field) =>
  field.name && field.name !== TOKEN && belongsTo(form, field) && !field.matches(':disabled') && !('unsent' in field.dataset) && !('ifChanged' in field.dataset && isAsOpened(field)) && (field.type !== 'radio' || field.checked));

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
  const items = new Map([...form.querySelectorAll('[data-item]:not(:disabled)')].filter((item) => belongsTo(form, item)).map((item) => [item, {}]));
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
  for (const name of named('splits')) body[name] = linesOf(body[name]);
  for (const name of named('numbers')) body[name] = Number(body[name]);
  for (const name of named('instants')) if (body[name]) body[name] = instantIn(form.elements.timezone?.value || form.dataset.zone, body[name]).toISOString();
  for (const name of named('nulls')) body[name] ||= null;
  for (const name of named('omits')) if (!body[name]) delete body[name];
  return form.dataset.wraps ? { [form.dataset.wraps]: nested(body) } : nested(body);
}

function fillInstants(within) {
  for (const field of within.querySelectorAll('[data-instant]')) {
    const date = new Date(field.dataset.instant);
    // These fields hold the browser's own time, with no zone.
    const local = new Date(date - date.getTimezoneOffset() * 60_000).toISOString();
    field.value = field.defaultValue = local.slice(0, field.type === 'date' ? 10 : 16);
  }
}
fillInstants(document);
// A part drawn again by `live_parts.js`.
document.addEventListener('kotbo:replaced', ({ target }) => fillInstants(target));

const writtenIn = (part) => JSON.stringify(bodyOf(part));
const partsOf = (element) => (element.matches('form') ? [...element.querySelectorAll('[data-also-writes]:not(:disabled)')] : []);
const contentOf = (form) => [form, ...partsOf(form)].map(writtenIn).join('\n');
const opened = new Map([...document.querySelectorAll('[data-also-writes]')].map((part) => [part, writtenIn(part)]));
const editedParts = (element) => partsOf(element).filter((part) => writtenIn(part) !== opened.get(part));
const saved = new Map([...document.querySelectorAll('form[data-guards]')].map((form) => [form, contentOf(form)]));

const EDITS = '[data-shown-edited], [data-needs-edits], [data-needs-saved]';

/** Whether `form`, which guards its edits, has any. */
export const isEdited = (form) => saved.has(form) && saved.get(form) !== contentOf(form);

/** Turns on or off what depends on whether `form` has edits. */
export function showEdits(form) {
  if (!saved.has(form)) return;
  const around = [form, ...document.querySelectorAll('[data-part-of]')].filter((part) => part === form || part.dataset.partOf === form.id);
  const parts = around.flatMap((part) => [...part.querySelectorAll(EDITS)]);
  if (!parts.length) return;
  const hasEdits = form.dataset.isNew !== undefined || isEdited(form);
  const isSaved = !hasEdits && form.dataset.hasRows === undefined;
  for (const part of parts) {
    if (part.dataset.shownEdited !== undefined) part.hidden = !hasEdits;
    else part.disabled = part.dataset.needsEdits !== undefined ? isSaved : !isSaved;
  }
}

/** Says that what `form` holds is what the server has. */
export function markSaved(form) {
  saved.set(form, contentOf(form));
  showEdits(form);
}

/** Says that the server has nothing of `form` yet: leaving the page loses it. */
export function markUnsaved(form) {
  saved.set(form, null);
  showEdits(form);
}

/** Guards the form of `drawn`, or `drawn` itself, that the server put in the place
 * of `form`: its edits are still those made since the last save. */
export function guardInstead(form, drawn) {
  if (!saved.has(form)) return;
  const name = form.hasAttribute('id') ? 'id' : 'action';
  const fresh = drawn.matches('form') ? drawn
    : [...drawn.querySelectorAll('form[data-guards]')].find((other) => other.getAttribute(name) === form.getAttribute(name));
  if (!fresh) return;
  const content = isEdited(form) ? saved.get(form) : contentOf(fresh);
  saved.delete(form);
  saved.set(fresh, content);
  showEdits(fresh);
}

// The edited forms whose place left the page, by their id, else by their address.
const parked = new Map();
const keyOf = (form) => form.getAttribute('id') ?? form.getAttribute('action');

/** Takes out of `part`, about to be drawn again, its `data-keeps` forms with edits,
 * but for `sent`: `unpark` puts them back. */
export function park(part, sent) {
  for (const form of part.querySelectorAll('form[data-keeps]')) {
    if (form === sent || !isEdited(form)) continue;
    parked.set(keyOf(form), form);
    form.remove();
  }
}

/** Puts the parked forms back in the place `document` has for them again. */
export function unpark() {
  for (const fresh of document.querySelectorAll('form[data-keeps]')) {
    const form = parked.get(keyOf(fresh));
    if (!form || form === fresh) continue;
    parked.delete(keyOf(fresh));
    fresh.replaceWith(form);
  }
}

/** The edited forms that wait for their place. */
export const parkedForms = () => [...parked.values()];

/** Forgets those among `forms`. */
export function forgetParked(forms = parkedForms()) {
  for (const form of forms) if (parked.get(keyOf(form)) === form) parked.delete(keyOf(form));
}

const isThere = (form) => form.isConnected || parked.get(keyOf(form)) === form;

/** Guards the forms `part` came with, and forgets those that left the page. */
export function guardNew(part) {
  fillInstants(part);
  for (const form of [...saved.keys()]) if (!isThere(form)) saved.delete(form);
  for (const form of [part, ...part.querySelectorAll('form')]) {
    if (form.matches('form[data-guards]') && !saved.has(form)) markSaved(form);
  }
  for (const own of [...opened.keys()]) if (!own.isConnected) opened.delete(own);
  for (const own of part.querySelectorAll('[data-also-writes]')) if (!opened.has(own)) opened.set(own, writtenIn(own));
}
document.addEventListener('kotbo:leaves', () => forgetParked());

saved.forEach((_, form) => showEdits(form));
for (const type of ['input', 'change']) document.addEventListener(type, ({ target }) => showEdits(target.form ?? target.closest('form')));

addEventListener('beforeunload', (event) => {
  // One that was taken out of the page has nothing left to lose.
  for (const [form, content] of saved) if (form.dataset.keeps !== 'quietly' && isThere(form) && contentOf(form) !== content) event.preventDefault();
});

document.addEventListener('click', ({ target }) => {
  const reverts = target.closest('button[data-reverts]');
  if (reverts) {
    saved.delete(reverts.form);
    openAgain();
  }
  const button = target.closest('button[data-writes]');
  if (!button || (button.dataset.sendsForm !== undefined && !button.formNoValidate && !button.form.reportValidity())) return;
  const { empties, sendsForm, body: own = '{}' } = button.dataset;
  if (empties) {
    const field = button.closest('[data-item]')?.querySelector(`[name="${empties}"]`) ?? button.form.elements[empties];
    field.value = '';
    field.dispatchEvent(new Event('change', { bubbles: true }));
  }
  const body = { ...(sendsForm !== undefined && bodyOf(button.form)), ...JSON.parse(own) };
  if (button.dataset.undo) later(button, body);
  else run(button, body);
});
document.addEventListener('submit', (event) => {
  if (!event.target.matches('form[data-writes]')) return;
  event.preventDefault();
  run(event.target, bodyOf(event.target));
});
// The text a list is searched by has no name: only what is picked counts.
document.addEventListener('change', ({ target }) => target.name && target.form?.matches('[data-submits-on-change]') && target.form.requestSubmit());
