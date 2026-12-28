// A list of the console searched by the server as one types:
//   <label class="admin-tools__search"><input data-searches="search">
//                          `?search=` follows it, the live parts of the page too
import { show } from 'kotbo/live-parts';
import { onPage } from 'kotbo/page';

const PAUSE = 350;
onPage('[data-searches]', (field, signal) => {
  const clear = field.closest('label').querySelector('[data-clears]');
  let pause;

  function search() {
    const address = new URL(location.href);
    const asked = field.value.trim();
    if (asked) address.searchParams.set(field.dataset.searches, asked);
    else address.searchParams.delete(field.dataset.searches);
    address.searchParams.delete('page');
    show(address.href);
  }

  field.addEventListener('input', () => {
    clear.hidden = !field.value;
    clearTimeout(pause);
    pause = setTimeout(search, PAUSE);
  });
  clear.addEventListener('click', () => {
    field.value = '';
    field.focus();
    field.dispatchEvent(new Event('input'));
  });
  document.addEventListener('keydown', (event) => {
    if (event.key !== '/' || event.ctrlKey || event.metaKey || event.altKey || document.querySelector('dialog[open]')) return;
    if (event.target.matches('input, textarea, [contenteditable]')) return;
    event.preventDefault();
    field.focus();
  }, { signal });
  signal.addEventListener('abort', () => clearTimeout(pause), { once: true });
});
