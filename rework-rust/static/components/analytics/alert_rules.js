// The form of an alert of Analytics (`data-alert-form`): a measure isn't
// followed at every step nor with every condition, and the rule is read back as
// a sentence while it is written.
//   data-sentence="If {metric}{where} {condition} {threshold}, {window}."
//   data-in="in {channel}"
const STEPS_BY_HOUR = ['messages', 'voiceMinutes', 'activeMembers', 'joins', 'leaves', 'netJoins'];
const stepsOf = (metric) => (metric === 'channelRate' ? ['hour'] : STEPS_BY_HOUR.includes(metric) ? ['hour', 'day', 'week'] : ['day', 'week']);
const conditionsOf = (metric) => (metric === 'channelRate' ? ['above', 'below'] : ['drop_pct', 'rise_pct', 'above', 'below']);

/** Leaves `select` the choices of `allowed`, and moves it to the first one if needed. */
function keep(select, allowed) {
  for (const option of select.options) {
    option.hidden = !allowed.includes(option.value);
    option.disabled = option.hidden;
  }
  if (!allowed.includes(select.value)) select.value = allowed[0];
}

const picked = (select) => (select.selectedOptions[0]?.textContent ?? '').trim();
const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');

function follow(form) {
  const { metric, window: step, condition, threshold, channelId } = form.elements;
  keep(step, stepsOf(metric.value));
  keep(condition, conditionsOf(metric.value));
  const isShare = condition.value.endsWith('_pct') || metric.value === 'unansweredRate';
  // The watched channel only counts while its field is shown.
  const channel = channelId.matches(':disabled') || !channelId.value ? '' : picked(channelId);
  form.querySelector('[data-alert-sentence]').textContent = filled(form.dataset.sentence, {
    metric: picked(metric).toLowerCase(),
    where: channel && ` ${filled(form.dataset.in, { channel })}`,
    condition: picked(condition).toLowerCase(),
    threshold: `${Number(threshold.value || 0).toLocaleString(document.documentElement.lang || undefined)}${isShare ? ' %' : ''}`,
    window: picked(step).toLowerCase(),
  });
}

// A question of the search (`questions/ask.js`) comes with its rule already
// written: the form of a new alert opens filled with it.
function openDraft() {
  let draft = null;
  try {
    draft = JSON.parse(sessionStorage.getItem('kotbo:alert-draft'));
    sessionStorage.removeItem('kotbo:alert-draft');
  } catch { /* storage refused: no draft */ }
  const dialog = document.getElementById('alert-new');
  const form = dialog?.querySelector('[data-alert-form]');
  if (!draft || !form) return;
  for (const name of ['name', 'metric', 'condition', 'threshold', 'window']) form.elements[name].value = draft[name];
  // The fields that depend on the measure follow it, then the watched channel is picked.
  form.elements.metric.dispatchEvent(new Event('change', { bubbles: true }));
  if (draft.channelId) {
    form.elements.channelId.value = draft.channelId;
    form.elements.channelId.dispatchEvent(new Event('change', { bubbles: true }));
  }
  dialog.showModal();
}

const followAll = (within) => within.querySelectorAll('[data-alert-form]').forEach(follow);
followAll(document);
openDraft();
document.addEventListener('kotbo:added', ({ target }) => followAll(target));
// After `dependent_fields.js`, which hides the watched channel first.
for (const kind of ['input', 'change']) {
  document.addEventListener(kind, ({ target }) => {
    const form = target.closest?.('[data-alert-form]');
    if (form) follow(form);
  });
}
