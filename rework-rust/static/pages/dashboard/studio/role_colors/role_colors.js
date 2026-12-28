// A name in the color picked, on both themes of Discord, as `RoleColors.svelte`. The
// server has the bot give the color to the role.
import { showColor } from 'kotbo/color-picker';
import { onPage } from 'kotbo/page';
import { contrast } from '../../../../shared/look/contrast.js';

/** Under it, a text is hard to read. */
const LEAST_CONTRAST = 3;

onPage('[data-role-colors]', (form) => {
  const { roleId, color } = form.elements;
  const names = form.querySelectorAll('[data-shown-name]');
  const usualName = names[0].textContent;

  function draw() {
    for (const name of names) {
      name.textContent = roleId.value ? roleId.selectedOptions[0].textContent : usualName;
      name.style.color = color.value;
    }
    for (const warning of form.querySelectorAll('[data-ground]')) warning.hidden = contrast(color.value, warning.dataset.ground) >= LEAST_CONTRAST;
    for (const choice of form.querySelectorAll('[data-palette]')) choice.setAttribute('aria-pressed', String(choice.dataset.palette === color.value));
    form.querySelector('[data-applies]').disabled = !roleId.value;
  }

  form.addEventListener('input', draw);
  form.addEventListener('click', ({ target }) => {
    const picked = target.closest('[data-palette]')?.dataset.palette;
    if (!picked) return;
    showColor(color, picked);
    draw();
  });
  draw();
});
