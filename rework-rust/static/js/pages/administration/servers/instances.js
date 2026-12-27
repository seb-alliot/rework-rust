// `/admin/instances` (`pages/administration/instances.html`): the window that bans
// a bot, filled from the button of its line.
import { onPage } from 'kotbo/page';

onPage('#ban', (dialog, signal) => {
  const form = dialog.querySelector('form');

  function draw() {
    for (const said of form.querySelectorAll('[data-when-mode]')) said.hidden = said.dataset.whenMode !== form.elements.mode.value;
  }

  document.addEventListener('click', ({ target }) => {
    const button = target.closest('[data-bans]');
    if (!button) return;
    const { bans, title, id, said } = button.dataset;
    form.reset();
    form.dataset.writes = bans;
    form.dataset.says = said;
    document.getElementById('ban-title').textContent = title;
    document.getElementById('ban-id').textContent = id;
    document.getElementById('ban-official').hidden = !('official' in button.dataset);
    draw();
    dialog.showModal();
  }, { signal });
  form.addEventListener('change', draw);
  // Before it is read to be sent.
  form.addEventListener('submit', () => { form.elements.reason.value = form.elements.reason.value.trim(); });
});
