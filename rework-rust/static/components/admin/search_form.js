// The field of `components/admin/search_form.html`: `/` leads to it, its cross
// empties it. Nothing is searched before it is validated.
import { onPage } from 'kotbo/page';

onPage('#searched', (field, signal) => {
  const clear = field.form.querySelector('[data-clears]');

  field.addEventListener('input', () => { clear.hidden = !field.value; });
  clear.addEventListener('click', () => {
    field.value = '';
    clear.hidden = true;
    field.focus();
  });
  document.addEventListener('keydown', (event) => {
    if (event.key !== '/' || event.ctrlKey || event.metaKey || event.altKey || document.querySelector('dialog[open]')) return;
    if (event.target.matches('input, textarea, [contenteditable]')) return;
    event.preventDefault();
    field.focus();
  }, { signal });
});
