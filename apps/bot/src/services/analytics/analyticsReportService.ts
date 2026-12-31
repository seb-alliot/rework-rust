/**
 * analyticsReportService.ts
 *
 * Rapports d'Analytics planifiés : chaque semaine (les 7 derniers jours) ou
 * chaque mois (le mois civil écoulé), envoyés dans un salon et/ou en MP aux
 * membres choisis, à l'heure locale du serveur. Le cron `analytics-reports`
 * passe toutes les 5 minutes et envoie ce qui est dû (`nextRunAt`).
 */

import { type Client } from 'discord.js';
import { zonedTimeToInstant } from '../../utils/timezone.js';
import prisma from '../../utils/db.js';
import { addDays, parseRange, type DateRange } from './contentAnalyticsService.js';
import { BucketZoner } from './zonedBuckets.js';

interface ScheduleTiming { frequency: string; weekday: number; monthDay: number; hour: number }

/** Prochain envoi strictement après `from`, à l'heure locale du serveur. */
export function computeNextRun(s: ScheduleTiming, timezone: string, from: Date): Date {
  const local = new BucketZoner(timezone).fromDate(from);
  for (let i = 0; i <= 62; i += 1) {
    const key = addDays(local.dateKey, i);
    const [y, mo, d] = key.split('-').map(Number) as [number, number, number];
    const weekday = new Date(Date.UTC(y, mo - 1, d)).getUTCDay();
    const due = s.frequency === 'monthly' ? d === s.monthDay : weekday === s.weekday;
    if (!due) continue;
    const instant = zonedTimeToInstant(Date.UTC(y, mo - 1, d, s.hour), timezone);
    if (instant.getTime() > from.getTime()) return instant;
  }
  // Inatteignable avec des réglages valides ; repli d'une semaine pour ne pas boucler.
  return new Date(from.getTime() + 7 * 24 * 3600 * 1000);
}

/** Période couverte : les 7 jours d'avant, ou le mois civil écoulé. */
export function reportRange(frequency: string, localToday: string): DateRange {
  if (frequency === 'monthly') {
    const [y, mo] = localToday.split('-').map(Number) as [number, number];
    const end = new Date(Date.UTC(y, mo - 1, 0)).toISOString().slice(0, 10);
    const start = `${end.slice(0, 7)}-01`;
    return parseRange(new URLSearchParams({ startDate: start, endDate: end }));
  }
  const end = addDays(localToday, -1);
  return parseRange(new URLSearchParams({ startDate: addDays(end, -6), endDate: end }));
}

/** Bornes UTC d'une periode de rapport, comme les autres sections. */
const rangeDates = (range: DateRange) => ({
  gte: new Date(`${range.start}T00:00:00Z`),
  lte: new Date(`${range.end}T23:59:59.999Z`),
});

/**
 * Ce que le bot a fait sur la periode, en chiffres : le rapport rappelle la
 * valeur de l'outil avec les resultats du serveur lui-meme, au lieu de ne
 * montrer que l'activite des membres. Seules les lignes non nulles s'affichent.
 */
export async function getKotboWork(client: Client, guildId: string, range: DateRange) {
  const createdAt = rangeDates(range);
  const botId = client.user?.id ?? null;
  const [spam, aegis, sanctions, tickets] = await Promise.all([
    prisma.spamDetectionSample.count({ where: { guildId, createdAt, shadow: false, action: { not: 'NONE' } } }),
    prisma.aegisDetection.count({ where: { guildId, createdAt, action: { notIn: ['NONE', 'REVIEW'] }, status: { not: 'DISMISSED' } } }),
    botId ? prisma.sanction.count({ where: { guildId, createdAt, moderatorUserId: botId } }) : Promise.resolve(0),
    prisma.ticket.count({ where: { guildId, closedAt: createdAt } }),
  ]);
  return { spam, aegis, sanctions, tickets };
}

/** Envoi immédiat, pour le bouton « Envoyer un essai » du dashboard. */
