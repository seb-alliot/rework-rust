// `forms/duration_presets.html`: « = 6 h » and the usual durations, as buttons.
const MINUTES = { day: 24 * 60, hour: 60, minute: 1 };

function written(minutes) {
  let left = Math.round(minutes);
  return Object.entries(MINUTES).map(([unit, length]) => {
    const count = Math.floor(left / length);
    left %= length;
    return count > 0 && new Intl.NumberFormat(document.documentElement.lang, { style: 'unit', unit, unitDisplay: 'short' }).format(count);
  }).filter(Boolean).join(' ');
}

for (const group of document.querySelectorAll('[data-presets-of]')) {
  const { presets, presetsOf, minutes } = group.dataset;
  const field = group.closest('form').elements[presetsOf];
  const buttons = presets.split(' ').map((preset) => {
    const button = Object.assign(document.createElement('button'), { type: 'button', value: preset, textContent: written(preset * minutes) });
    button.addEventListener('click', () => {
      field.value = preset;
      field.dispatchEvent(new Event('input', { bubbles: true }));
    });
    return button;
  });
  group.append(...buttons);
  const follow = () => {
    const length = field.value > 0 ? written(field.value * minutes) : '';
    group.querySelector('output').textContent = length && `= ${length}`;
    for (const button of buttons) button.setAttribute('aria-pressed', button.value === field.value);
  };
  field.addEventListener('input', follow);
  follow();
}
