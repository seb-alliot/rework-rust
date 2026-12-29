/**
 * sectionInsightsService.ts
 *
 * Analyses poussées des sections Croissance, Modération, Staff et Contenu :
 *   - croissance : arrivées par source jour par jour, départs selon
 *     l'ancienneté, part des arrivés repartis en moins de 24 h ;
 *   - modération : sanctions par type dans le temps, par modérateur, récidive,
 *     délai entre l'incident rapporté et la sanction ;
 *   - staff : délai de première réponse et de résolution des tickets, charge
 *     par membre du staff, heures où les tickets attendent le plus ;
 *   - contenu : mots qui montent ou baissent par rapport à la période d'avant.
 */

import { SanctionType } from '@prisma/client';
import type { Client } from 'discord.js';
import { prismaRead } from '../../utils/db.js';
import { dayKeys, type DateRange } from './contentAnalyticsService.js';

const rangeDates = (range: DateRange) => ({
  gte: new Date(`${range.start}T00:00:00Z`),
  lte: new Date(`${range.end}T23:59:59.999Z`),
});
const prevDates = (range: DateRange) => ({
  gte: new Date(`${range.prevStart}T00:00:00Z`),
  lte: new Date(`${range.prevEnd}T23:59:59.999Z`),
});

export function median(values: number[]): number | null {
  if (values.length === 0) return null;
  const s = [...values].sort((a, b) => a - b);
  const mid = Math.floor(s.length / 2);
  return s.length % 2 ? s[mid]! : (s[mid - 1]! + s[mid]!) / 2;
}

const pct = (part: number, whole: number) => (whole > 0 ? Math.round((part / whole) * 1000) / 10 : null);

// ── Croissance ─────────────────────────────────────────────────────────────

// ── Modération ─────────────────────────────────────────────────────────────

export const SANCTION_TYPES = Object.values(SanctionType);

export async function getModerationTrends(client: Client, guildId: string, range: DateRange) {
  const guild = client.guilds.cache.get(guildId) ?? null;
  const [rows, prevRows, reports] = await Promise.all([
    prismaRead.sanction.findMany({
      where: { guildId, createdAt: rangeDates(range), archivedAt: null },
      select: { id: true, type: true, targetUserId: true, targetTag: true, moderatorUserId: true, moderatorTag: true, createdAt: true },
      take: 50_000,
    }),
    prismaRead.sanction.findMany({
      where: { guildId, createdAt: prevDates(range), archivedAt: null },
      select: { type: true, targetUserId: true, moderatorUserId: true },
      take: 50_000,
    }),
    prismaRead.sanctionReport.findMany({
      where: { guildId, createdAt: rangeDates(range), sanctionId: { not: null } },
      select: { sanctionId: true, incidentAt: true },
      take: 20_000,
    }),
  ]);

  const days = dayKeys(range.start, range.end);
  const dayIndex = new Map(days.map((d, i) => [d, i]));
  const byType = new Map<string, number[]>(SANCTION_TYPES.map((t) => [t, new Array<number>(days.length).fill(0)]));
  for (const r of rows) {
    const i = dayIndex.get(r.createdAt.toISOString().slice(0, 10));
    if (i !== undefined) byType.get(r.type)![i]! += 1;
  }

  const countBy = <T>(list: T[], key: (item: T) => string) => {
    const out = new Map<string, number>();
    for (const item of list) out.set(key(item), (out.get(key(item)) ?? 0) + 1);
    return out;
  };

  const modNow = new Map<string, { count: number; tag: string | null; types: Record<string, number> }>();
  for (const r of rows) {
    const e = modNow.get(r.moderatorUserId) ?? { count: 0, tag: r.moderatorTag, types: {} };
    e.count += 1;
    e.types[r.type] = (e.types[r.type] ?? 0) + 1;
    modNow.set(r.moderatorUserId, e);
  }
  const modPrev = countBy(prevRows, (r) => r.moderatorUserId);

  const targets = countBy(rows, (r) => r.targetUserId);
  const prevTargets = countBy(prevRows, (r) => r.targetUserId);
  const repeat = [...targets.entries()].filter(([, n]) => n >= 2);
  const lastOf = new Map<string, { at: Date; tag: string | null }>();
  for (const r of rows) {
    const cur = lastOf.get(r.targetUserId);
    if (!cur || r.createdAt > cur.at) lastOf.set(r.targetUserId, { at: r.createdAt, tag: r.targetTag });
  }

  const createdOf = new Map(rows.map((r) => [r.id, r.createdAt]));
  const delays = reports
    .map((rep) => {
      const created = rep.sanctionId ? createdOf.get(rep.sanctionId) : undefined;
      return created ? Math.max(0, (created.getTime() - rep.incidentAt.getTime()) / 1000) : null;
    })
    .filter((d): d is number => d !== null && d < 30 * 24 * 3600);

  const name = (id: string, tag: string | null) => guild?.members.cache.get(id)?.displayName ?? tag ?? null;

  return {
    range,
    total: rows.length,
    previousTotal: prevRows.length,
    byType: {
      dates: days,
      series: SANCTION_TYPES.map((t) => ({ type: t, total: byType.get(t)!.reduce((s, v) => s + v, 0), values: byType.get(t)! })).filter((s) => s.total > 0),
    },
    moderators: [...modNow.entries()]
      .map(([userId, e]) => ({ userId, name: name(userId, e.tag), count: e.count, previous: modPrev.get(userId) ?? 0, types: e.types, share: pct(e.count, rows.length) ?? 0 }))
      .sort((a, b) => b.count - a.count)
      .slice(0, 15),
    recidivism: {
      sanctioned: targets.size,
      repeat: repeat.length,
      rate: pct(repeat.length, targets.size),
      previousRate: pct([...prevTargets.values()].filter((n) => n >= 2).length, prevTargets.size),
      offenders: repeat
        .sort((a, b) => b[1] - a[1])
        .slice(0, 15)
        .map(([userId, count]) => ({ userId, name: name(userId, lastOf.get(userId)?.tag ?? null), count, last: lastOf.get(userId)?.at.toISOString() ?? null })),
    },
    reportDelay: { reports: delays.length, medianSec: median(delays) },
  };
}

// ── Staff ──────────────────────────────────────────────────────────────────

// ── Mots en hausse ─────────────────────────────────────────────────────────

