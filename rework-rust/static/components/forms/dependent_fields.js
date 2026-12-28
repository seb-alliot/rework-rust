// Fields that depend on another one of their form.
//   <fieldset data-when="type" data-is="A B">  shown, and sent, only while the
//                                              field `type` is A or B; `*` is
//                                              any value, and "" none; a checkbox
//                                              that isn't checked has none
//                                              in an item (`data-item`), its own
//                                              field of that name comes first
//   `data-over="15"`                           instead of `data-is`: only while the
//                                              field is a number greater than 15
//   `data-stays-shown`                         it is greyed instead of hidden
//   `data-stays-sent`                          it is sent all the same, whatever
//                                              it holds
//   <select data-fills="cron">                 writes the picked value in the field
//                                              `cron`, shown when it is empty: the
//                                              member then writes their own
//   <div data-part-of="ID">                    belongs to the form of this id, which
//                                              can't be around it: it holds others
const nameOf = (field) => field.dataset.field ?? field.name;

/** The form `part` depends on. */
function formOf(part) {
  const around = part.closest('form, [data-part-of]');
  return around?.dataset.partOf ? document.getElementById(around.dataset.partOf) : around;
}

const partsOf = (form) => [form, ...document.querySelectorAll('[data-part-of]')].filter((part) => part === form || part.dataset.partOf === form.id);

function valueFor(part) {
  const named = (fields) => [...fields].filter((field) => nameOf(field) === part.dataset.when);
  const own = named(part.closest('[data-item]')?.querySelectorAll('[name]') ?? []);
  const fields = own.length ? own : named(formOf(part)?.elements ?? []);
  return fields.find(({ type, checked }) => checked || !['checkbox', 'radio'].includes(type))?.value ?? '';
}

function follow(part) {
  const { is, over, staysShown, staysSent } = part.dataset;
  const value = valueFor(part);
  let isOff = is === '*' ? !value : !is?.split(' ').includes(value);
  if (over !== undefined) isOff = !(Number(value) > Number(over));
  part.disabled = isOff && staysSent === undefined;
  part.inert = isOff;
  part.hidden = isOff && staysShown === undefined;
}

// What is sent without being seen must not hold the form back: the browser
// doesn't check a read-only field.
function release(within) {
  for (const field of within.querySelectorAll('[data-stays-sent] :is(input, textarea)')) field.readOnly = Boolean(field.closest('[inert]'));
}

function followAll(within) {
  // The well-being names its own parts this way, with neither.
  within.querySelectorAll('[data-when]:is([data-is], [data-over])').forEach(follow);
  release(within);
}

function fill(select) {
  const field = select.form.elements[select.dataset.fills];
  if (select.value) field.value = select.value;
  field.closest('[data-own-value]').hidden = Boolean(select.value);
}

// Before the other scripts read the form: a part not shown yet isn't sent.
document.addEventListener('change', ({ target }) => {
  if (target.matches('[data-fills]')) fill(target);
  if (!target.form) return;
  for (const part of partsOf(target.form)) {
    part.querySelectorAll(`[data-when="${nameOf(target)}"]`).forEach((one) => { if (formOf(one) === target.form) follow(one); });
    release(part);
  }
}, true);
// A number is followed as it is typed.
document.addEventListener('input', ({ target }) => {
  if (target.type !== 'number' || !target.form) return;
  for (const part of partsOf(target.form)) part.querySelectorAll(`[data-when="${nameOf(target)}"][data-over]`).forEach(follow);
});
// A row added by `repeated_rows.js`, or a page. Before the scripts that read the fields.
document.addEventListener('kotbo:added', ({ target }) => followAll(target), { capture: true });
document.querySelectorAll('[data-stays-sent][data-when]').forEach(follow);
release(document);
