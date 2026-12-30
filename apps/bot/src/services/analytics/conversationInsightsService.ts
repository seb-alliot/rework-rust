/**
 * conversationInsightsService.ts
 *
 * Salons et conversation d'Analytics :
 *   - temps de réponse : délai médian avant qu'un autre membre réponde, part
 *     des prises de parole restées sans réponse, par salon et jour par jour ;
 *   - concentration : part de l'activité faite par les 1 % / 10 % les plus
 *     actifs, indice de Gini, courbe de Lorenz ;
 *   - santé des salons : morts, en déclin, saturés, avec un score et une
 *     suggestion (archiver, relancer, découper) ;
 *   - réseau : groupes de membres qui se parlent, membres « ponts » entre
 *     groupes, paires les plus liées, membres actifs que personne ne relance.
 */

import { Prisma } from '@prisma/client';
import { type Client, type Guild } from 'discord.js';
import { prismaRead } from '../../utils/db.js';
import { fillForgottenNames } from './channelRegistryService.js';
import { dayKeys, hasUserScope, scopeSql, type AnalyticsScope, type DateRange } from './contentAnalyticsService.js';

function channelParent(guild: Guild | null, id: string): string {
  const channel = guild?.channels.cache.get(id);
  return channel?.isThread() && channel.parentId ? channel.parentId : id;
}

// ── Temps de réponse ───────────────────────────────────────────────────────

export interface ResponseCounts {
  answered: number;
  unanswered: number;
  delaySumSec: number;
  under1m: number;
  under5m: number;
  under15m: number;
  under1h: number;
  under6h: number;
}

const BUCKETS: Array<{ key: keyof ResponseCounts; from: number; to: number }> = [
  { key: 'under1m', from: 0, to: 60 },
  { key: 'under5m', from: 60, to: 300 },
  { key: 'under15m', from: 300, to: 900 },
  { key: 'under1h', from: 900, to: 3600 },
  { key: 'under6h', from: 3600, to: 21600 },
];

const empty = (): ResponseCounts => ({ answered: 0, unanswered: 0, delaySumSec: 0, under1m: 0, under5m: 0, under15m: 0, under1h: 0, under6h: 0 });

function addCounts(a: ResponseCounts, b: ResponseCounts): ResponseCounts {
  const out = { ...a };
  for (const k of Object.keys(out) as Array<keyof ResponseCounts>) out[k] += b[k];
  return out;
}

/** Médiane estimée en secondes, par interpolation dans la tranche qui la contient. */
export function medianFromBuckets(c: ResponseCounts): number | null {
  const total = BUCKETS.reduce((s, b) => s + c[b.key], 0);
  if (total === 0) return null;
  const half = total / 2;
  let seen = 0;
  for (const b of BUCKETS) {
    const n = c[b.key];
    if (seen + n >= half && n > 0) return Math.round(b.from + ((half - seen) / n) * (b.to - b.from));
    seen += n;
  }
  return BUCKETS[BUCKETS.length - 1]!.to;
}

function summary(c: ResponseCounts) {
  const turns = c.answered + c.unanswered;
  return {
    turns,
    answered: c.answered,
    unanswered: c.unanswered,
    unansweredRate: turns > 0 ? Math.round((c.unanswered / turns) * 1000) / 10 : null,
    medianSec: medianFromBuckets(c),
    avgSec: c.answered > 0 ? Math.round(c.delaySumSec / c.answered) : null,
    buckets: BUCKETS.map((b) => ({ key: b.key, count: c[b.key] })),
  };
}

const RESPONSE_SUM = Prisma.sql`
  SUM("answered")::int AS "answered", SUM("unanswered")::int AS "unanswered", SUM("delaySumSec")::int AS "delaySumSec",
  SUM("under1m")::int AS "under1m", SUM("under5m")::int AS "under5m", SUM("under15m")::int AS "under15m",
  SUM("under1h")::int AS "under1h", SUM("under6h")::int AS "under6h"`;

export async function getResponseTimes(client: Client, guildId: string, range: DateRange, scope: AnalyticsScope) {
  const guild = client.guilds.cache.get(guildId) ?? null;
  const channels = scopeSql(scope, { users: false });
  const [byChannel, byDay, prevRows] = await Promise.all([
    prismaRead.$queryRaw<Array<ResponseCounts & { channelId: string }>>`
      SELECT "channelId", ${RESPONSE_SUM} FROM "channel_response_daily_stats"
      WHERE "guildId" = ${guildId} AND "dateKey" >= ${range.start} AND "dateKey" <= ${range.end}${channels}
      GROUP BY "channelId"
    `,
    prismaRead.$queryRaw<Array<ResponseCounts & { dateKey: string }>>`
      SELECT "dateKey", ${RESPONSE_SUM} FROM "channel_response_daily_stats"
      WHERE "guildId" = ${guildId} AND "dateKey" >= ${range.start} AND "dateKey" <= ${range.end}${channels}
      GROUP BY "dateKey"
    `,
    prismaRead.$queryRaw<ResponseCounts[]>`
      SELECT ${RESPONSE_SUM} FROM "channel_response_daily_stats"
      WHERE "guildId" = ${guildId} AND "dateKey" >= ${range.prevStart} AND "dateKey" <= ${range.prevEnd}${channels}
    `,
  ]);

  const folded = new Map<string, ResponseCounts>();
  let total = empty();
  for (const row of byChannel) {
    const id = channelParent(guild, row.channelId);
    const counts = { ...empty(), ...Object.fromEntries(Object.keys(empty()).map((k) => [k, Number(row[k as keyof ResponseCounts] ?? 0)])) } as ResponseCounts;
    folded.set(id, addCounts(folded.get(id) ?? empty(), counts));
    total = addCounts(total, counts);
  }
  const dayMap = new Map(byDay.map((r) => [r.dateKey, r]));
  const prev = prevRows[0] ? ({ ...empty(), ...prevRows[0] } as ResponseCounts) : empty();
  for (const k of Object.keys(prev) as Array<keyof ResponseCounts>) prev[k] = Number(prev[k] ?? 0);

  return {
    range,
    userIgnored: hasUserScope(scope),
    total: summary(total),
    previous: summary(prev),
    daily: dayKeys(range.start, range.end).map((dateKey) => {
      const r = dayMap.get(dateKey);
      const counts = r ? ({ ...empty(), ...r } as ResponseCounts) : empty();
      const s = summary(counts);
      return { dateKey, medianSec: s.medianSec, unansweredRate: s.unansweredRate, turns: s.turns };
    }),
    channels: await fillForgottenNames(
      guildId,
      [...folded.entries()]
        .map(([channelId, counts]) => ({ channelId, name: guild?.channels.cache.get(channelId)?.name ?? null, ...summary(counts) }))
        .filter((c) => c.turns > 0)
        .sort((a, b) => b.turns - a.turns)
        .slice(0, 50),
    ),
  };
}
