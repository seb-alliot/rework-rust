// Fields that depend on another one of their form.
//   <fieldset data-when="type" data-is="A B">  shown, and sent, only while the
//                                              field `type` is A or B; `*` is
//                                              any value, and "" none; a checkbox
//                                              that isn't checked has none
//   `data-stays-shown`                         it is greyed instead of hidden
//   <select data-fills="cron">                 writes the picked value in the field
//                                              `cron`, shown when it is empty: the
//                                              member then writes their own
function follow(part) {
  const field = part.closest('form').elements[part.dataset.when];
  const { is, staysShown } = part.dataset;
  const value = field.type === 'checkbox' && !field.checked ? '' : field.value;
  part.disabled = is === '*' ? !value : !is.split(' ').includes(value);
  part.hidden = part.disabled && staysShown === undefined;
}

function fill(select) {
  const field = select.form.elements[select.dataset.fills];
  if (select.value) field.value = select.value;
  field.closest('[data-own-value]').hidden = Boolean(select.value);
}

document.addEventListener('change', ({ target }) => {
  if (target.matches('[data-fills]')) fill(target);
  target.form?.querySelectorAll(`[data-when="${target.name}"]`).forEach(follow);
});
