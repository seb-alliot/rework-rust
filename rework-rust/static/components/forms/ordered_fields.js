// `<input data-at-least="other" data-too-low="…">`: a number refused under that of
// the field `other` of its form. Before `live_errors.js`, which says it.
for (const field of document.querySelectorAll('[data-at-least]')) {
  const other = field.form.elements[field.dataset.atLeast];
  const check = () => {
    const isTooLow = field.value !== '' && other.value !== '' && Number(field.value) < Number(other.value);
    field.setCustomValidity(isTooLow ? field.dataset.tooLow : '');
  };
  // Before the form hears it.
  for (const one of [field, other]) one.addEventListener('input', check);
  check();
}
