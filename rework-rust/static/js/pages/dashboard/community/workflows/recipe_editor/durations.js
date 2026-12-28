// `durationUnits.ts`: a duration said in « 2 hours », kept in seconds.
import { text } from '../dom.js';

/** `durationUnits.ts`: a duration said in « 2 hours », kept in seconds. */
export const DURATION_UNITS = [
  { unit: 'seconds', seconds: 1 },
  { unit: 'minutes', seconds: 60 },
  { unit: 'hours', seconds: 3600 },
  { unit: 'days', seconds: 86_400 },
];

export const UNIT_LABELS = () => ({
  seconds: text.wf_unit_seconds,
  minutes: text.wf_unit_minutes,
  hours: text.wf_unit_hours,
  days: text.wf_unit_days,
});

export function splitDuration(seconds) {
  const fitting = [...DURATION_UNITS].reverse().find((entry) => seconds >= entry.seconds && seconds % entry.seconds === 0);
  const unit = fitting ?? DURATION_UNITS[0];
  return { amount: seconds / unit.seconds, unit: unit.unit };
}

export function toSeconds(amount, unit) {
  const size = DURATION_UNITS.find((entry) => entry.unit === unit)?.seconds ?? 1;
  return Math.max(1, Math.round(amount * size));
}
