// When an automation runs by itself, as `ScheduleField.svelte`.
// A control calls `onChange(value, quiet)`: `quiet` while one types, so that the
// editor keeps the field (and its caret) instead of drawing everything again.
import { DEFAULT_SCHEDULE, cronToSchedule, isValidCron, scheduleToCron } from '../workflow_format/cron.js';
import { el, fill, text } from '../dom.js';

const WEEKDAYS = () => [
  text.wf_day_sunday, text.wf_day_monday, text.wf_day_tuesday, text.wf_day_wednesday,
  text.wf_day_thursday, text.wf_day_friday, text.wf_day_saturday,
];

const FREQUENCIES = () => [
  ['hourly', text.wf_freq_hourly],
  ['daily', text.wf_freq_daily],
  ['weekly', text.wf_freq_weekly],
  ['monthly', text.wf_freq_monthly],
];

/**
 * `ScheduleField.svelte`: frequency and time picked from lists, the cron
 * pattern deduced; the raw pattern for what they can't say. `rawMode` is kept
 * by the editor across its redraws.
 */
export function scheduleField({ value, zone, rawMode, onRawMode, onChange }) {
  const preset = cronToSchedule(value);
  const showRaw = rawMode || (value.trim() !== '' && preset === null);
  const current = preset ?? DEFAULT_SCHEDULE;
  const patch = (change, quiet = false) => onChange(scheduleToCron({ ...current, ...change }), quiet);
  const box = el('div', { class: 'wf-schedule' });

  if (showRaw) {
    const invalid = () => value.trim() !== '' && !isValidCron(value);
    const input = el('input', { type: 'text', class: 'input input--sm wf-mono wf-schedule__raw', 'aria-label': text.wf_schedule_cron, placeholder: '0 9 * * *', value });
    const hint = el('span', { class: 'wf-small wf-quiet' });
    const refresh = () => {
      input.classList.toggle('is-invalid', invalid());
      hint.textContent = invalid() ? text.wf_schedule_invalid : text.wf_schedule_raw_hint;
    };
    input.addEventListener('input', () => {
      value = input.value;
      refresh();
      onChange(input.value, true);
    });
    refresh();
    box.append(input, hint);
    if (preset !== null) {
      box.append(el('button', { type: 'button', class: 'wf-link', onclick: () => onRawMode(false) }, text.wf_schedule_simple));
    }
  } else {
    const frequency = el('select', { class: 'input input--sm', 'aria-label': text.wf_schedule_frequency },
      FREQUENCIES().map(([each, label]) => el('option', { value: each }, label)));
    frequency.value = current.frequency;
    frequency.addEventListener('change', () => patch({ frequency: frequency.value }));
    box.append(frequency);
    if (current.frequency === 'weekly') {
      const weekday = el('select', { class: 'input input--sm', 'aria-label': text.wf_schedule_weekday },
        WEEKDAYS().map((label, index) => el('option', { value: index }, label)));
      weekday.value = String(current.weekday);
      weekday.addEventListener('change', () => patch({ weekday: Number(weekday.value) }));
      box.append(weekday);
    }
    if (current.frequency === 'monthly') {
      const day = el('select', { class: 'input input--sm', 'aria-label': text.wf_schedule_monthday },
        Array.from({ length: 31 }, (_, index) => el('option', { value: index + 1 }, fill(text.wf_schedule_day, { n: index + 1 }))));
      day.value = String(current.day);
      day.addEventListener('change', () => patch({ day: Number(day.value) }));
      box.append(day);
    }
    if (current.frequency === 'hourly') {
      const minute = el('input', { type: 'number', min: 0, max: 59, class: 'input input--sm wf-narrow', 'aria-label': text.wf_schedule_at_minute, value: current.minute });
      minute.addEventListener('input', () => patch({ minute: Number(minute.value) }, true));
      box.append(el('span', { class: 'wf-quiet' }, text.wf_schedule_at_minute), minute);
    } else {
      const time = el('input', {
        type: 'time',
        class: 'input input--sm wf-time',
        'aria-label': text.wf_schedule_time,
        value: `${String(current.hour).padStart(2, '0')}:${String(current.minute).padStart(2, '0')}`,
      });
      time.addEventListener('input', () => {
        const [hour, minute] = time.value.split(':').map(Number);
        if (!Number.isNaN(hour) && !Number.isNaN(minute)) patch({ hour, minute }, true);
      });
      box.append(el('span', { class: 'wf-quiet' }, text.wf_schedule_at), time);
    }
    box.append(el('button', { type: 'button', class: 'wf-link wf-link--quiet', onclick: () => onRawMode(true) }, text.wf_schedule_advanced));
  }
  // The pattern runs in the server's time zone, not the browser's.
  if (zone) box.append(el('span', { class: 'wf-small wf-quiet wf-whole' }, fill(text.wf_schedule_timezone, { zone })));
  return box;
}
