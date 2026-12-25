// A name in the color picked, on both themes of Discord, as `RoleColors.svelte`. The
// server has the bot give the color to the role.
import { showColor } from 'kotbo/color-picker';

/** Under it, a text is hard to read. */
const LEAST_CONTRAST = 3;

const form = document.querySelector('[data-role-colors]');
const { roleId, color } = form.elements;
const names = form.querySelectorAll('[data-shown-name]');
const usualName = names[0].textContent;

/** How bright `#rrggbb` is, as WCAG counts it. */
function luminance(code) {
  const [red, green, blue] = [1, 3, 5].map((at) => {
    const share = parseInt(code.slice(at, at + 2), 16) / 255;
    return share <= 0.03928 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

function contrast(one, other) {
  const [darker, lighter] = [luminance(one), luminance(other)].sort((a, b) => a - b);
  return (lighter + 0.05) / (darker + 0.05);
}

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
