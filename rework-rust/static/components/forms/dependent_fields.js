// Fields that depend on another one of their form.
//   <fieldset data-when="type" data-is="A B">  shown, and sent, only while the
//                                              field `type` is A or B; `*` is
//                                              any value, and "" none; a checkbox
//                                              that isn't checked has none
//                                              in an item (`data-item`), its own
//                                              field of that name comes first
//   `data-stays-shown`                         it is greyed instead of hidden
//   `data-stays-sent`                          it is sent all the same, whatever
//                                              it holds
//   <select data-fills="cron">                 writes the picked value in the field
//                                              `cron`, shown when it is empty: the
//                                              member then writes their own
const nameOf = (field) => field.dataset.field ?? field.name;

function valueFor(part) {
  const named = (fields) => [...fields].filter((field) => nameOf(field) === part.dataset.when);
  const own = named(part.closest('[data-item]')?.querySelectorAll('[name]') ?? []);
  const fields = own.length ? own : named(part.closest('form').elements);
  return fields.find(({ type, checked }) => checked || !['checkbox', 'radio'].includes(type))?.value ?? '';
}

function follow(part) {
  const { is, staysShown, staysSent } = part.dataset;
  const value = valueFor(part);
  const isOff = is === '*' ? !value : !is.split(' ').includes(value);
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
  within.querySelectorAll('[data-when]').forEach(follow);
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
  target.form?.querySelectorAll(`[data-when="${nameOf(target)}"]`).forEach(follow);
  if (target.form) release(target.form);
}, true);
// A row added by `repeated_rows.js`.
document.addEventListener('kotbo:added', ({ target }) => followAll(target));
document.querySelectorAll('[data-stays-sent][data-when]').forEach(follow);
release(document);
