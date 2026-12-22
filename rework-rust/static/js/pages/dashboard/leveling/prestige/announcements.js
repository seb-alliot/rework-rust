// The announcements of the prestige: `components/prestige/announcements.html`.
// Shows each message as Discord will, the usual one while it is empty.
const form = document.getElementById('prestige-messages');
const sample = JSON.parse(form.dataset.sample);

function show() {
  for (const place of form.querySelectorAll('[data-previews]')) {
    const written = document.getElementById(place.dataset.previews).value.trim() || place.dataset.usual;
    place.textContent = written.replace(/\{(user|tier|from|rp)\}/g, (_, name) => sample[name]);
  }
}
form.addEventListener('input', show);
show();
