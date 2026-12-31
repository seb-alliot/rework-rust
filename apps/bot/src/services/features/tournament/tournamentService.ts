import prisma from '../../../utils/db.js';
import { getDashboardUrl } from '../../../api/shared.js';
import * as m from '../../../lib/paraglide/messages.js';
import { resolveGuildLocale, type BotLocale } from '../../../utils/i18n.js';
import { readTournamentSettings } from './bracket.js';

export function tournamentPublicUrl(guildId: string, eventId: string) {
  return `${getDashboardUrl().replace(/\/$/, '')}/${guildId}/tournaments/${eventId}`;
}

/** Pourquoi on ne peut plus s'inscrire, ou null si c'est ouvert. */
export function registrationBlocker(
  event: { status: string; config: unknown },
  stats: { seeded: boolean; count: number },
  locale: BotLocale = 'fr',
): string | null {
  if (event.status === 'COMPLETED' || event.status === 'CANCELLED') return m.x6_tourn_reg_closed({}, { locale });
  if (stats.seeded) return m.x6_tourn_reg_started({}, { locale });
  const { maxEntries } = readTournamentSettings(event.config);
  if (maxEntries && stats.count >= maxEntries) return m.x6_tourn_full({ max: maxEntries }, { locale });
  return null;
}

export async function tournamentRegistrationBlocker(event: { id: string; status: string; config: unknown }, locale?: BotLocale) {
  const loc = locale ?? await resolveGuildLocale((event as { guildId?: string }).guildId);
  const [seeded, count] = await Promise.all([
    prisma.customEventRegistration.count({ where: { eventId: event.id, seed: { not: null } } }),
    prisma.customEventRegistration.count({ where: { eventId: event.id } }),
  ]);
  return registrationBlocker(event, { seeded: seeded > 0, count }, loc);
}
