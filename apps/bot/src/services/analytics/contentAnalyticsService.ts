/**
 * contentAnalyticsService.ts
 *
 * Lectures de la nouvelle page Analytics : stats de contenu, activité filtrée,
 * arbre des salons par catégorie, détail d'une catégorie, options de filtres.
 *
 * Toutes les fonctions prennent une période (clés de jour UTC, bornes
 * incluses) et, pour celles qui s'y prêtent, un périmètre : salons retenus,
 * membres retenus (rôle), membres exclus (staff).
 */

import { Prisma } from '@prisma/client';
import { type Client, type Guild } from 'discord.js';
import { prismaRead } from '../../utils/db.js';
import { fillForgottenNames } from './channelRegistryService.js';

// ── Période et périmètre ───────────────────────────────────────────────────

export interface DateRange {
  start: string;
  end: string;
  /** Période de même longueur juste avant, pour les écarts. */
  prevStart: string;
  prevEnd: string;
  days: number;
}

const DAY_MS = 24 * 3600 * 1000;
export const keyOf = (d: Date) => d.toISOString().slice(0, 10);
export const addDays = (key: string, n: number) => keyOf(new Date(Date.parse(`${key}T00:00:00Z`) + n * DAY_MS));

/** `period` en jours (1 à 365) ou `startDate`/`endDate` (ISO ou datetime-local). */
export function parseRange(params: URLSearchParams, now = new Date()): DateRange {
  const startRaw = params.get('startDate');
  const endRaw = params.get('endDate');
  let start: string;
  let end: string;
  if (startRaw && endRaw && !Number.isNaN(Date.parse(startRaw)) && !Number.isNaN(Date.parse(endRaw))) {
    start = keyOf(new Date(startRaw));
    end = keyOf(new Date(endRaw));
    if (start > end) [start, end] = [end, start];
    // Au-delà d'un an, les requêtes par membre deviennent lourdes pour peu d'intérêt.
    if (Date.parse(end) - Date.parse(start) > 365 * DAY_MS) start = addDays(end, -365);
  } else {
    const period = Math.min(365, Math.max(1, Number.parseInt(params.get('period') ?? '30', 10) || 30));
    end = keyOf(now);
    start = addDays(end, -(period - 1));
  }
  const days = Math.round((Date.parse(end) - Date.parse(start)) / DAY_MS) + 1;
  return { start, end, prevEnd: addDays(start, -1), prevStart: addDays(start, -days), days };
}

export interface AnalyticsScope {
  /** Salons retenus (null = tous). Une catégorie est dépliée en ses salons. */
  channelIds: string[] | null;
  /** Membres retenus (null = tous), par exemple les porteurs d'un rôle. */
  userIds: string[] | null;
  /** Membres exclus, par exemple le staff. */
  excludeUserIds: string[];
  channelFilter: string | null;
  roleFilter: string | null;
  excludeStaff: boolean;
  /** Type de salon, tag et ancienneté demandés, pour les clés de cache. */
  extra?: string;
}

export const hasUserScope = (scope: AnalyticsScope) => scope.userIds !== null || scope.excludeUserIds.length > 0;

/** Conditions SQL sur "channelId" / "userId" selon le périmètre. `alias` préfixe les colonnes. */
export function scopeSql(scope: AnalyticsScope, opts: { channels?: boolean; users?: boolean } = {}): Prisma.Sql {
  const parts: Prisma.Sql[] = [];
  if (opts.channels !== false && scope.channelIds) {
    parts.push(scope.channelIds.length > 0 ? Prisma.sql`"channelId" IN (${Prisma.join(scope.channelIds)})` : Prisma.sql`FALSE`);
  }
  if (opts.users !== false) {
    if (scope.userIds) parts.push(scope.userIds.length > 0 ? Prisma.sql`"userId" IN (${Prisma.join(scope.userIds)})` : Prisma.sql`FALSE`);
    if (scope.excludeUserIds.length > 0) parts.push(Prisma.sql`"userId" NOT IN (${Prisma.join(scope.excludeUserIds)})`);
  }
  return parts.length === 0 ? Prisma.empty : Prisma.sql` AND ${Prisma.join(parts, ' AND ')}`;
}

// ── Activité filtrée ───────────────────────────────────────────────────────

export interface DayRow { dateKey: string; messages: number; voiceMinutes: number }

export function dayKeys(start: string, end: string): string[] {
  const keys: string[] = [];
  for (let k = start; k <= end; k = addDays(k, 1)) keys.push(k);
  return keys;
}

export async function dailyActivity(guildId: string, start: string, end: string, scope: AnalyticsScope): Promise<{ rows: DayRow[]; voiceAvailable: boolean }> {
  const users = hasUserScope(scope);
  if (scope.channelIds && users) {
    // Salon ET membres : seules les stats de contenu croisent les deux. Pas de vocal.
    const rows = await prismaRead.$queryRaw<DayRow[]>`
      SELECT "dateKey", SUM("messages")::int AS "messages", 0 AS "voiceMinutes"
      FROM "message_content_daily_stats"
      WHERE "guildId" = ${guildId} AND "dateKey" >= ${start} AND "dateKey" <= ${end}${scopeSql(scope)}
      GROUP BY "dateKey"
    `;
    return { rows, voiceAvailable: false };
  }
  if (scope.channelIds) {
    const rows = await prismaRead.$queryRaw<DayRow[]>`
      SELECT "dateKey", SUM("messagesCount")::int AS "messages", SUM("voiceMinutes")::int AS "voiceMinutes"
      FROM "channel_daily_stats"
      WHERE "guildId" = ${guildId} AND "dateKey" >= ${start} AND "dateKey" <= ${end}${scopeSql(scope, { users: false })}
      GROUP BY "dateKey"
    `;
    return { rows, voiceAvailable: true };
  }
  if (users) {
    const rows = await prismaRead.$queryRaw<DayRow[]>`
      SELECT "dateKey", SUM("messagesCount")::int AS "messages", SUM("voiceMinutes")::int AS "voiceMinutes"
      FROM "member_daily_stats"
      WHERE "guildId" = ${guildId} AND "dateKey" >= ${start} AND "dateKey" <= ${end}${scopeSql(scope, { channels: false })}
      GROUP BY "dateKey"
    `;
    return { rows, voiceAvailable: true };
  }
  const rows = await prismaRead.$queryRaw<DayRow[]>`
    SELECT "dateKey", "messagesCount"::int AS "messages", "voiceMinutes"::int AS "voiceMinutes"
    FROM "guild_daily_stats"
    WHERE "guildId" = ${guildId} AND "dateKey" >= ${start} AND "dateKey" <= ${end}
  `;
  return { rows, voiceAvailable: true };
}

async function activeMembers(guildId: string, start: string, end: string, scope: AnalyticsScope): Promise<number> {
  if (scope.channelIds) {
    const rows = await prismaRead.$queryRaw<Array<{ n: number }>>`
      SELECT COUNT(DISTINCT "userId")::int AS n FROM "message_content_daily_stats"
      WHERE "guildId" = ${guildId} AND "dateKey" >= ${start} AND "dateKey" <= ${end} AND "messages" > 0${scopeSql(scope)}
    `;
    return rows[0]?.n ?? 0;
  }
  const rows = await prismaRead.$queryRaw<Array<{ n: number }>>`
    SELECT COUNT(DISTINCT "userId")::int AS n FROM "member_daily_stats"
    WHERE "guildId" = ${guildId} AND "dateKey" >= ${start} AND "dateKey" <= ${end}
      AND ("messagesCount" > 0 OR "voiceMinutes" > 0)${scopeSql(scope, { channels: false })}
  `;
  return rows[0]?.n ?? 0;
}

async function joinsAndLeaves(guildId: string, start: string, end: string): Promise<{ joined: number; left: number }> {
  const agg = await prismaRead.guildDailyStat.aggregate({
    where: { guildId, dateKey: { gte: start, lte: end } },
    _sum: { membersJoined: true, membersLeft: true },
  });
  return { joined: agg._sum.membersJoined ?? 0, left: agg._sum.membersLeft ?? 0 };
}

/** Regroupe les fils sous leur salon parent, puis retrie. */
function foldTopChannels(guild: Guild | null, rows: Array<{ channelId: string; messages: number }>) {
  const byId = new Map<string, { channelId: string; name: string | null; messages: number }>();
  for (const row of rows) {
    const channel = guild?.channels.cache.get(row.channelId);
    const id = channel?.isThread() && channel.parentId ? channel.parentId : row.channelId;
    const entry = byId.get(id) ?? { channelId: id, name: guild?.channels.cache.get(id)?.name ?? null, messages: 0 };
    entry.messages += row.messages;
    byId.set(id, entry);
  }
  return [...byId.values()].sort((a, b) => b.messages - a.messages);
}

export async function getActivityAnalytics(client: Client, guildId: string, range: DateRange, scope: AnalyticsScope, includeBots = false) {
  const guild = client.guilds.cache.get(guildId) ?? null;
  const [cur, prev, activeNow, activePrev, flowNow, flowPrev, topChannelRows] = await Promise.all([
    dailyActivity(guildId, range.start, range.end, scope),
    dailyActivity(guildId, range.prevStart, range.prevEnd, scope),
    activeMembers(guildId, range.start, range.end, scope),
    activeMembers(guildId, range.prevStart, range.prevEnd, scope),
    joinsAndLeaves(guildId, range.start, range.end),
    joinsAndLeaves(guildId, range.prevStart, range.prevEnd),
    prismaRead.$queryRaw<Array<{ channelId: string; messages: number }>>`
      SELECT "channelId", SUM("messagesCount")::int AS "messages"
      FROM "channel_daily_stats"
      WHERE "guildId" = ${guildId} AND "dateKey" >= ${range.start} AND "dateKey" <= ${range.end}${scopeSql(scope, { users: false })}
      GROUP BY "channelId" ORDER BY "messages" DESC LIMIT 40
    `,
  ]);

  const byDay = (rows: DayRow[]) => new Map(rows.map((r) => [r.dateKey, r]));
  const curMap = byDay(cur.rows);
  const prevMap = byDay(prev.rows);
  const prevKeys = dayKeys(range.prevStart, range.prevEnd);
  const series = dayKeys(range.start, range.end).map((key, i) => ({
    dateKey: key,
    messages: curMap.get(key)?.messages ?? 0,
    voiceMinutes: curMap.get(key)?.voiceMinutes ?? 0,
    prevMessages: prevMap.get(prevKeys[i]!)?.messages ?? 0,
    prevVoiceMinutes: prevMap.get(prevKeys[i]!)?.voiceMinutes ?? 0,
  }));
  const sum = (key: 'messages' | 'voiceMinutes' | 'prevMessages' | 'prevVoiceMinutes') => series.reduce((s, d) => s + d[key], 0);

  const memberCount = guild
    ? includeBots
      ? guild.memberCount
      : Math.max(0, guild.memberCount - guild.members.cache.filter((m) => m.user.bot).size)
    : null;

  return {
    range,
    voiceAvailable: cur.voiceAvailable,
    joinsFiltered: false,
    kpis: {
      messages: { value: sum('messages'), previous: sum('prevMessages') },
      activeMembers: { value: activeNow, previous: activePrev },
      voiceMinutes: { value: sum('voiceMinutes'), previous: sum('prevVoiceMinutes') },
      netJoins: { value: flowNow.joined - flowNow.left, previous: flowPrev.joined - flowPrev.left },
      joined: flowNow.joined,
      left: flowNow.left,
      memberCount,
    },
    series,
    topChannels: (await fillForgottenNames(guildId, foldTopChannels(guild, topChannelRows).slice(0, 5))),
  };
}

// ── Options de filtres ─────────────────────────────────────────────────────
