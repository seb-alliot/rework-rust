// AegisAI (`pages/dashboard/security/aegis.html`): the question asked before
// the first start, the presets and the scale that follow the thresholds, and
// the test of a sentence, placed on that scale.
const MIN_GAP = 8;
const clamp = (value) => Math.min(100, Math.max(0, value));

// Never asked whether the messages may train the model: the switch asks first.
for (const toggle of document.querySelectorAll('[data-asks-consent]')) {
  toggle.addEventListener('click', (event) => {
    event.preventDefault();
    document.getElementById(toggle.dataset.asksConsent)?.showModal();
  });
}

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
  const name = scale.getAttribute('aria-label').split(' : ')[0];
  const placed = marker !== undefined && pin ? `, ${marker}` : '';
  scale.setAttribute('aria-label', `${name} : ${warnedName} ${review}, ${automaticName} ${auto}${placed}`);
}

const sensitivity = document.querySelector('[data-aegis-sensitivity]');
if (sensitivity) {
  const form = sensitivity.closest('form');
  const review = form.elements.reviewThreshold;
  const auto = form.elements.autoThreshold;
  const presets = JSON.parse(sensitivity.dataset.presets);
  const error = sensitivity.querySelector('[data-threshold-error]');
  let marker;

  const follow = () => {
    const [r, a] = [Number(review.value), Number(auto.value)];
    for (const input of [review, auto]) form.querySelector(`output[for="${input.id}"]`).value = input.value;
    for (const scale of sensitivity.querySelectorAll('[data-aegis-scale] .aegis-scale')) drawScale(scale, r, a, marker);
    const wrong = a <= r;
    error.hidden = !wrong;
    auto.setCustomValidity(wrong ? error.textContent : '');
    const preset = Object.entries(presets).find(([, [pr, pa]]) => pr === r && pa === a)?.[0] ?? 'custom';
    for (const radio of form.querySelectorAll('input[name=preset]')) radio.checked = radio.value === preset;
    if (marker !== undefined) verdict(marker);
  };
  for (const input of [review, auto]) input.addEventListener('input', follow);
  form.addEventListener('change', ({ target }) => {
    if (target.name !== 'preset' || !presets[target.value] || presets[target.value][0] < 0) return;
    [review.value, auto.value] = presets[target.value];
    review.dispatchEvent(new Event('input', { bubbles: true }));
  });

  // The test of a sentence: nothing saved, nothing shared.
  const tester = sensitivity.querySelector('[data-aegis-tester]');
  const result = tester.querySelector('[data-test-result]');
  const emotions = JSON.parse(tester.dataset.emotions);
  const zoneOf = (points) => (points >= Number(auto.value) ? 'auto' : points >= Number(review.value) ? 'review' : 'none');
  const verdict = (points) => {
    const zone = zoneOf(points);
    const says = tester.dataset[`says${zone[0].toUpperCase()}${zone.slice(1)}`];
    result.querySelector('[data-verdict]').textContent = says;
    result.querySelector('[data-toxicity]').className = `aegis-zone--${zone}`;
  };
  document.getElementById('aegis-test').addEventListener('kotbo:written', (event) => {
    event.preventDefault();
    const { toxicity, emotion, saved } = event.detail.answer;
    marker = Math.round(toxicity * 100);
    result.querySelector('[data-toxicity]').textContent = `${marker} / 100`;
    result.querySelector('[data-emotion-dot]').className = `aegis-emotion aegis-emotion--${emotion?.label}`;
    result.querySelector('[data-emotion]').textContent = emotions[emotion?.label] ?? '—';
    result.querySelector('[data-emotion-score]').textContent = emotion ? ` · ${Math.round(emotion.score * 100)} %` : '';
    result.querySelector('[data-shared]').hidden = !saved;
    result.hidden = false;
    follow();
  });
}
