// `/admin/achievements` (`pages/administration/achievements.html`): an achievement
// is given once the id typed looks like one.
import { onPage } from 'kotbo/page';

onPage('#award-form', (form) => {
  const { userId, note } = form.elements;
  const button = form.querySelector('button');

  function draw() {
    button.disabled = !userId.validity.valid;
    button.title = button.disabled ? button.dataset.why : '';
  }

  userId.addEventListener('input', draw);
  userId.addEventListener('change', () => { userId.value = userId.value.trim(); });
  form.addEventListener('htmx:beforeSwap', ({ detail }) => {
    if (detail.isError) return;
    userId.value = '';
    note.value = '';
    draw();
  });
  draw();
});
