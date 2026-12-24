// `<form data-live-errors>`: says under a field what is wrong with it, once it
// was edited or left, and at once for what a script refuses
// (`setCustomValidity`). `data-refused` is what to say, the browser's own words
// otherwise. The message goes at the end of the `.field`, or of the row of
// `repeated_rows.js`.
const edited = new WeakSet();
const placeOf = (field) => field.closest('.field, [data-row]');

function say(field) {
  const place = placeOf(field);
  if (!place || !field.willValidate || !field.name) return;
  const { valid, customError } = field.validity;
  const isShown = !valid && (customError || edited.has(field));
  let message = place.querySelector(':scope > [data-live-error]');
  if (isShown) {
    if (!message) {
      message = Object.assign(document.createElement('p'), { className: 'field__error', role: 'alert' });
      message.dataset.liveError = '';
      place.append(message);
    }
    const said = customError ? field.validationMessage : field.dataset.refused || field.validationMessage;
    // Read aloud again otherwise.
    if (message.textContent !== said) message.textContent = said;
    field.setAttribute('aria-invalid', 'true');
  } else {
    message?.remove();
    field.removeAttribute('aria-invalid');
  }
}

const formOf = ({ target }) => target.closest?.('form[data-live-errors]');
const sayAll = (form) => [...form.elements].forEach(say);

for (const type of ['input', 'change', 'focusout']) {
  document.addEventListener(type, (event) => {
    const form = formOf(event);
    if (!form) return;
    if (event.target.name) edited.add(event.target);
    sayAll(form);
  });
}
// Saving was refused: the browser can't lead to a field it doesn't show.
document.addEventListener('invalid', (event) => {
  if (!formOf(event)) return;
  edited.add(event.target);
  say(event.target);
  if (!event.target.offsetParent) placeOf(event.target)?.scrollIntoView({ block: 'center' });
}, { capture: true });
const sayAllIn = (within) => within.querySelectorAll('form[data-live-errors]').forEach(sayAll);
sayAllIn(document);
// A part of the page drawn again.
document.addEventListener('kotbo:replaced', ({ target }) => sayAllIn(target));
