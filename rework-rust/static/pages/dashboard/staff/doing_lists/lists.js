// The form of a list is checked before it goes.
const KEY = /^[A-Z][A-Z0-9]{1,9}$/;

// Caught on its way down: a form refused isn't sent.
document.addEventListener('submit', (event) => {
  const form = event.target;
  if (form.id !== 'dl-list-form') return;
  const { nameNeeded, keyRefused } = form.dataset;
  const key = form.elements.key.value.trim().toUpperCase();
  const refusal = (!form.elements.name.value.trim() && nameNeeded) || (key && !KEY.test(key) && keyRefused) || '';
  const error = document.getElementById('dl-list-error');
  error.textContent = refusal;
  error.hidden = !refusal;
  if (!refusal) return;
  event.preventDefault();
  event.stopPropagation();
}, { capture: true });
