// Two controls more of the editor in sentences, made as those of `fields.js`:
// `ThresholdField.svelte` and `ButtonFilterField.svelte`.
import { el, text } from './dom.js';

/** `TRIGGER_THRESHOLD_KEY` and `TRIGGER_BUTTON_FILTER_KEY` of the shared catalogue: not
 *  imported from `catalog.js`, which only has them once generated from the new one. */
export const TRIGGER_THRESHOLD_KEY = 'threshold';
export const TRIGGER_BUTTON_FILTER_KEY = 'buttonKeys';

/** The unit after the number, and how often the trigger goes off. */
const UNITS = {
  OnMessageMilestone: ['wf_threshold_messages', 'wf_threshold_hint'],
  OnVoiceMilestone: ['wf_threshold_voice', 'wf_threshold_hint'],
  OnReputationMilestone: ['wf_threshold_reputation', 'wf_threshold_hint'],
  OnReactionMilestone: ['wf_threshold_reactions', 'wf_threshold_hint_reactions'],
  OnCountingMilestone: ['wf_threshold_counting', 'wf_threshold_hint_counting'],
  OnTowerClimbed: ['wf_threshold_tower', 'wf_threshold_hint_tower'],
};

/** The milestone of a trigger, read as a sentence. `min` and `max` are those of the catalogue. */
export function thresholdField({ triggerType, value, min = 1, max, onChange }) {
  const [unit, hint] = UNITS[triggerType] ?? UNITS.OnMessageMilestone;
  const input = el('input', { type: 'number', min, max, step: 1, class: 'input input--sm wf-narrow', value: Number(value) || '' });
  input.addEventListener('input', () => onChange(Math.trunc(Number(input.value)), true));
  return el('div', { class: 'wf-days' },
    el('label', { class: 'wf-days__row' }, el('span', {}, text.wf_threshold_prefix), input, el('span', {}, text[unit])),
    el('p', { class: 'wf-small wf-quiet' }, text[hint]),
  );
}

/** The keys of the buttons listened to, free text the bot reads. */
export function buttonFilterField({ value, onChange }) {
  const input = el('input', { type: 'text', class: 'input input--sm', placeholder: text.wf_button_filter_placeholder, value: typeof value === 'string' ? value : '' });
  input.addEventListener('input', () => onChange(input.value, true));
  return el('label', { class: 'wf-field' },
    el('span', { class: 'wf-label' }, text.wf_button_filter_label),
    input,
    el('span', { class: 'wf-small wf-quiet' }, text.wf_button_filter_hint),
  );
}
