import type { BotLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

export const REMINDER_REPEATS = ['daily', 'weekly', 'monthly'] as const;
export type ReminderRepeat = (typeof REMINDER_REPEATS)[number];

/** Répétition reçue d'une saisie ou lue en base ; inconnue ou vide, `null` (le rappel ne part qu'une fois). */
export function parseReminderRepeat(value: unknown): ReminderRepeat | null {
  return REMINDER_REPEATS.find((repeat) => repeat === value) ?? null;
}

const REPEAT_LABELS = {
  daily: m.x9_reminder_repeat_daily,
  weekly: m.x9_reminder_repeat_weekly,
  monthly: m.x9_reminder_repeat_monthly,
} as const satisfies Record<ReminderRepeat, unknown>;

/** « Chaque semaine »… ou `null` pour un rappel qui ne part qu'une fois. */
export function reminderRepeatLabel(value: unknown, locale: BotLocale): string | null {
  const repeat = parseReminderRepeat(value);
  return repeat && REPEAT_LABELS[repeat]({}, { locale });
}
