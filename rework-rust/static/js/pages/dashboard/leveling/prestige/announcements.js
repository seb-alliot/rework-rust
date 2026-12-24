// The announcements of the prestige: `components/prestige/announcements.html`.
// Shows each message as Discord will, the usual one while it is empty.
function show() {
  const form = document.getElementById('prestige-messages');
  if (!form) return;
  const sample = JSON.parse(form.dataset.sample);
  for (const place of form.querySelectorAll('[data-previews]')) {
    const written = document.getElementById(place.dataset.previews).value.trim() || place.dataset.usual;
    place.textContent = written.replace(/\{(user|tier|from|rp)\}/g, (_, name) => sample[name]);
  }
}
document.addEventListener('input', ({ target }) => {
  if (target.form?.id === 'prestige-messages') show();
});
document.addEventListener('kotbo:added', show);
show();
