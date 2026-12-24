// The simple settings: `forms/mode_switch.html` and `forms/step_slider.html`. The
// fields hold the settings, a slider only shows the notch nearest to them until it
// is moved. `[data-off-grid]`, in the same part: said when they are on none.
// Load it before `dependent_fields.js`, which shows the part of the picked mode.
const slidersOf = (form) => [...form.querySelectorAll('input[data-steps]')];
const fieldOf = (slider, name) => slider.form.elements[name];
const mean = (values) => values.reduce((sum, value) => sum + value, 0) / values.length;

function nearest(slider, steps) {
  const names = slider.dataset.compares.split(' ');
  const held = mean(names.map((name) => Number(fieldOf(slider, name).value)));
  const gaps = steps.map((step) => Math.abs(mean(names.map((name) => step[name])) - held));
  return gaps.indexOf(Math.min(...gaps));
}

function isOnGrid(slider) {
  const { steps, onlyIf } = slider.dataset;
  if (onlyIf && !fieldOf(slider, onlyIf).checked) return true;
  return JSON.parse(steps).some((step) => Object.entries(step).every(([name, value]) => Number(fieldOf(slider, name).value) === value));
}

function follow(form) {
  const sliders = slidersOf(form);
  for (const slider of sliders) {
    const at = nearest(slider, JSON.parse(slider.dataset.steps));
    const name = JSON.parse(slider.dataset.names)[at];
    slider.value = at + 1;
    slider.setAttribute('aria-valuetext', name);
    slider.previousElementSibling.querySelector('output').value = name;
  }
  for (const notice of form.querySelectorAll('[data-off-grid]')) {
    const part = notice.closest('[data-when]');
    notice.hidden = sliders.filter((slider) => slider.closest('[data-when]') === part).every(isOnGrid);
  }
}

// Before the other scripts read the fields.
document.addEventListener('input', ({ target }) => {
  if (!target.form) return;
  if (target.matches('input[data-steps]')) {
    const step = JSON.parse(target.dataset.steps)[target.value - 1];
    for (const [name, value] of Object.entries(step)) fieldOf(target, name).value = value;
  }
  if (slidersOf(target.form).length) follow(target.form);
}, true);

function remembered(key) {
  try { return localStorage.getItem(key); } catch { return null; }
}

function recall(box) {
  const { remembers } = box.dataset;
  const radios = [...box.querySelectorAll('input')];
  const { form, name } = radios[0];
  // Settings made one by one are on no notch: shown as they are.
  const fits = slidersOf(form).filter((slider) => slider.closest('[data-when]').dataset.when === name).every(isOnGrid);
  const mode = remembered(remembers) === 'advanced' || !fits ? 'advanced' : 'simple';
  for (const radio of radios) radio.checked = radio.value === mode;
  box.addEventListener('change', ({ target }) => {
    try { localStorage.setItem(remembers, target.value); } catch { /* The mode is only not kept. */ }
  });
}

function start(within) {
  within.querySelectorAll('[data-remembers]').forEach(recall);
  for (const form of within.querySelectorAll('form')) if (slidersOf(form).length) follow(form);
}
start(document);
// A part of the page drawn again.
document.addEventListener('kotbo:added', ({ target }) => start(target));
