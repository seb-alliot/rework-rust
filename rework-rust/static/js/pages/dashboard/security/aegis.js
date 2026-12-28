// AegisAI (`pages/dashboard/security/_aegis.html`): the question asked before
// the first start, the presets and the scales that follow the thresholds.
import { COLON, labeled } from 'kotbo/labeled';

const MIN_GAP = 8;
const clamp = (value) => Math.min(100, Math.max(0, value));

// Never asked whether the messages may train the model: the switch asks first.
document.addEventListener('click', (event) => {
  const toggle = event.target.closest('[data-asks-consent]');
  if (!toggle) return;
  event.preventDefault();
  document.getElementById(toggle.dataset.asksConsent)?.showModal();
});

/** Draws a scale (`components/aegis/scale.html`) for these thresholds. */
function drawScale(scale, review, auto, marker) {
  const [r, a] = [clamp(review), clamp(auto)];
  const [none, warned, automatic] = scale.querySelectorAll('.aegis-scale__track > span:not(.aegis-scale__marker)');
  none.style.width = `${r}%`;
  warned.style.width = `${a - r}%`;
  automatic.style.width = `${100 - a}%`;
  const pin = scale.querySelector('.aegis-scale__marker');
  if (pin && marker !== undefined) pin.style.left = `${clamp(marker)}%`;
  const labels = [[0, '0']];
  if (a - r < MIN_GAP) labels.push([(r + a) / 2, `${review}–${auto}`]);
  else labels.push([r, String(review)], [a, String(auto)]);
  if (100 - a >= MIN_GAP) labels.push([100, '100']);
  scale.querySelector('.aegis-scale__labels').replaceChildren(...labels.map(([at, text]) => {
    const label = document.createElement('span');
    label.textContent = text;
    label.style.left = `${at}%`;
    label.style.transform = `translateX(-${at}%)`;
    return label;
  }));
  const [, warnedName, automaticName] = [...scale.querySelectorAll('.aegis-scale__legend span')].map((zone) => zone.textContent);
  const name = scale.getAttribute('aria-label').split(`${COLON} `)[0];
  const placed = marker !== undefined && pin ? `, ${marker}` : '';
  scale.setAttribute('aria-label', labeled(name, `${warnedName} ${review}, ${automaticName} ${auto}${placed}`));
}

const zoneOf = (points, review, auto) => (points >= auto ? 'auto' : points >= review ? 'review' : 'none');

/** Draws what the thresholds of `form` change around them. */
function follow(form) {
  const sensitivity = form.querySelector('[data-aegis-sensitivity]');
  const { reviewThreshold: review, autoThreshold: auto } = form.elements;
  const [r, a] = [Number(review.value), Number(auto.value)];
  for (const input of [review, auto]) form.querySelector(`output[for="${input.id}"]`).value = input.value;
  const result = sensitivity.querySelector('[data-tested]');
  const tested = result ? Number(result.dataset.tested) : undefined;
  for (const scale of sensitivity.querySelectorAll('[data-aegis-scale] .aegis-scale')) drawScale(scale, r, a, tested);
  const error = sensitivity.querySelector('[data-threshold-error]');
  const wrong = a <= r;
  error.hidden = !wrong;
  auto.setCustomValidity(wrong ? error.textContent : '');
  const preset = Object.entries(presetsOf(form)).find(([, [pr, pa]]) => pr === r && pa === a)?.[0] ?? 'custom';
  for (const radio of form.querySelectorAll('input[name=preset]')) radio.checked = radio.value === preset;
  if (!result) return;
  const zone = zoneOf(tested, r, a);
  const says = sensitivity.querySelector('[data-aegis-tester]').dataset[`says${zone[0].toUpperCase()}${zone.slice(1)}`];
  result.querySelector('[data-verdict]').textContent = says;
  result.querySelector('[data-toxicity]').className = `aegis-zone--${zone}`;
}

const presetsOf = (form) => JSON.parse(form.querySelector('[data-aegis-sensitivity]').dataset.presets);

document.addEventListener('input', ({ target }) => {
  if (target.matches('#reviewThreshold, #autoThreshold')) follow(target.form);
});
document.addEventListener('change', ({ target }) => {
  if (!target.matches('#aegis-settings input[name=preset]')) return;
  const preset = presetsOf(target.form)[target.value];
  if (!preset || preset[0] < 0) return;
  const { reviewThreshold, autoThreshold } = target.form.elements;
  [reviewThreshold.value, autoThreshold.value] = preset;
  reviewThreshold.dispatchEvent(new Event('input', { bubbles: true }));
});
