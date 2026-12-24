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

function dress(group) {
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

function dressAll(within) {
  for (const group of within.querySelectorAll('[data-presets-of]')) if (!group.querySelector('button')) dress(group);
}
dressAll(document);
// A part drawn again by the server.
document.addEventListener('kotbo:added', ({ target }) => dressAll(target));
