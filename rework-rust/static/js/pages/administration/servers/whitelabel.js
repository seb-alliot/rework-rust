// `/admin/whitelabel` (`pages/administration/whitelabel.html`): the window that
// makes an instance, sent once it is complete.
import { onPage } from 'kotbo/page';

onPage('#new-instance', (dialog, signal) => {
  const form = dialog.querySelector('form');
  const submit = form.querySelector('[type="submit"]');
  const picker = document.getElementById('brand-color-pick');
  const { brandColor } = form.elements;

  function draw() {
    submit.disabled = !form.checkValidity();
    submit.title = submit.disabled ? submit.dataset.why : '';
    if (/^#[\da-f]{6}$/i.test(brandColor.value)) picker.value = brandColor.value;
  }

  picker.addEventListener('input', () => { brandColor.value = picker.value; });
  form.addEventListener('input', draw);
  document.addEventListener('click', ({ target }) => {
    if (!target.closest('[data-opens="new-instance"]')) return;
    form.reset();
    draw();
  }, { signal });

  // The server picked is on its way: refused, it can be picked again.
  document.addEventListener('kotbo:write', ({ target }) => {
    if (target.matches('[data-attaches]')) target.reset();
  }, { capture: true, signal });
});
