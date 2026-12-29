import { DEFAULT_TIMEZONE, toWallClockUtcMs, zonedTimeToInstant } from '@kotbo/contracts';
import { prismaRead as prisma } from '../../utils/db.js';
import { BucketZoner, ZONE_MARGIN_DAYS, shiftKey } from './zonedBuckets.js';

/** Instant reel auquel commence le jour `dateKey` dans un fuseau donne. */
function zonedDayStart(dateKey: string, timezone: string): Date {
  const [year, month, day] = dateKey.split('-').map(Number);
  const wallClock = toWallClockUtcMs(year, (month ?? 1) - 1, day ?? 1);
  if (wallClock === null) return new Date(`${dateKey}T00:00:00.000Z`);
  return zonedTimeToInstant(wallClock, timezone);
}

/**
 * Get activity grouped by channel categories
 */
export const getChannelCategoryActivity = async (guildId: string, options: { startDate?: string, endDate?: string } = {}) => {
  const channelStats = await prisma.channelDailyStat.findMany({
    where: {
      guildId,
      dateKey: {
        gte: options.startDate,
        lte: options.endDate
      }
    }
  });

  // This would ideally require category information from Discord or a mapping
  // For now, we aggregate by channel and the caller can enrich with categories if they have the guild object
  const channelTotals: Record<string, number> = {};
  channelStats.forEach(s => {
    channelTotals[s.channelId] = (channelTotals[s.channelId] || 0) + s.messagesCount;
  });

  return Object.entries(channelTotals).map(([channelId, messages]) => ({ channelId, messages }));
};

function countCalendarDaysPerWeekday(startKey: string, endKey: string): Record<number, number> {
  const counts: Record<number, number> = { 0: 0, 1: 0, 2: 0, 3: 0, 4: 0, 5: 0, 6: 0 };
  const cursor = new Date(`${startKey}T12:00:00.000Z`);
  const end = new Date(`${endKey}T12:00:00.000Z`);
  while (cursor <= end) {
    counts[cursor.getUTCDay()]++;
    cursor.setUTCDate(cursor.getUTCDate() + 1);
  }
  return counts;
}

function createEmptyHeatmapGrid() {
  const grid: Record<number, Record<number, { messages: number; voice: number; active: number; joins: number; leaves: number }>> = {};
  for (let dow = 0; dow < 7; dow++) {
    grid[dow] = {};
    for (let hour = 0; hour < 24; hour++) {
      grid[dow][hour] = { messages: 0, voice: 0, active: 0, joins: 0, leaves: 0 };
    }
  }
  return grid;
}

/**
 * Get hourly heatmap data (for visualization)
 *
 * `timezone` est le fuseau de lecture : les creneaux sont stockes en UTC, mais
 * une grille jour x heure ne veut rien dire tant qu'elle n'est pas ramenee a
 * l'heure murale de celui qui la regarde.
 */
export const getHourlyHeatmapData = async (guildId: string, options: { days?: number, startDate?: string|null, endDate?: string|null, timezone?: string } = {}) => {
  const days = options.days || 30;
  const endKey = options.endDate || new Date().toISOString().split('T')[0];
  let startKey = options.startDate;

  const finalEndKey = endKey.split('T')[0];
  if (!startKey) {
    const startDate = new Date(finalEndKey);
    startDate.setDate(startDate.getDate() - days);
    startKey = startDate.toISOString().split('T')[0];
  }
  const finalStartKey = startKey.split('T')[0];
  const zoner = new BucketZoner(options.timezone ?? DEFAULT_TIMEZONE);
  // Bornes de la plage **locale**, converties en instants reels : a Paris, le
  // 1er mars commence a 23h UTC le 28 fevrier.
  const rangeStart = zonedDayStart(finalStartKey, zoner.timezone);
  const rangeEnd = new Date(zonedDayStart(shiftKey(finalEndKey, 1), zoner.timezone).getTime() - 1);
  const daysPerWeekday = countCalendarDaysPerWeekday(finalStartKey, finalEndKey);

  const hourlyStats = await prisma.guildHourlyStat.findMany({
    where: {
      guildId,
      // Elargi d'un jour de chaque cote : le decalage fait entrer dans la
      // plage locale des creneaux UTC de la veille ou du lendemain. Le tri
      // final se fait sur les cles converties.
      dateKey: {
        gte: shiftKey(finalStartKey, -ZONE_MARGIN_DAYS),
        lte: shiftKey(finalEndKey, ZONE_MARGIN_DAYS)
      }
    },
    orderBy: [{ dateKey: 'asc' }, { hour: 'asc' }]
  });

  /** Creneaux ramenes au fuseau de lecture, hors plage exclus. */
  const zonedStats = hourlyStats.flatMap(stat => {
    const bucket = zoner.fromKeyHour(stat.dateKey, stat.hour);
    if (bucket.dateKey < finalStartKey || bucket.dateKey > finalEndKey) return [];
    return [{ stat, bucket }];
  });

  const heatmapData = createEmptyHeatmapGrid();

  zonedStats.forEach(({ stat, bucket }) => {
    heatmapData[bucket.weekday][bucket.hour].messages += stat.messagesCount;
    heatmapData[bucket.weekday][bucket.hour].voice += stat.voiceMinutes;
    heatmapData[bucket.weekday][bucket.hour].active += stat.activeMembers;
  });

  const [joinProfiles, leaveProfiles] = await Promise.all([
    prisma.memberProfile.findMany({
      where: {
        guildId,
        isBot: false,
        guildJoinedAt: { gte: rangeStart, lte: rangeEnd },
      },
      select: { guildJoinedAt: true },
    }),
    prisma.memberProfile.findMany({
      where: {
        guildId,
        isBot: false,
        guildLeftAt: { gte: rangeStart, lte: rangeEnd },
      },
      select: { guildLeftAt: true },
    }),
  ]);

  let fluxEvents = joinProfiles.length + leaveProfiles.length;

  if (fluxEvents > 0) {
    for (const profile of joinProfiles) {
      if (!profile.guildJoinedAt) continue;
      const { weekday, hour } = zoner.fromDate(profile.guildJoinedAt);
      heatmapData[weekday][hour].joins += 1;
    }

    for (const profile of leaveProfiles) {
      if (!profile.guildLeftAt) continue;
      const { weekday, hour } = zoner.fromDate(profile.guildLeftAt);
      heatmapData[weekday][hour].leaves += 1;
    }
  } else {
    zonedStats.forEach(({ stat, bucket }) => {
      heatmapData[bucket.weekday][bucket.hour].joins += stat.joinsCount;
      heatmapData[bucket.weekday][bucket.hour].leaves += stat.leavesCount;
    });
    fluxEvents = zonedStats.reduce((sum, { stat }) => sum + stat.joinsCount + stat.leavesCount, 0);
  }

  // Dernier recours : stats journalières membersJoined / membersLeft réparties sur la journée
  if (fluxEvents === 0) {
    const dailyStats = await prisma.guildDailyStat.findMany({
      where: {
        guildId,
        dateKey: { gte: finalStartKey, lte: finalEndKey },
        OR: [{ membersJoined: { gt: 0 } }, { membersLeft: { gt: 0 } }],
      },
      select: { dateKey: true, membersJoined: true, membersLeft: true },
    });

    for (const day of dailyStats) {
      const date = new Date(day.dateKey + 'T00:00:00Z');
      const dow = date.getUTCDay();
      const joinsPerHour = day.membersJoined / 24;
      const leavesPerHour = day.membersLeft / 24;
      for (let hour = 0; hour < 24; hour++) {
        heatmapData[dow][hour].joins += joinsPerHour;
        heatmapData[dow][hour].leaves += leavesPerHour;
      }
    }
  }

  const normalized: Record<number, Record<number, { messages: number; voice: number; active: number; joins: number; leaves: number; net: number }>> = {};
  for (let dow = 0; dow < 7; dow++) {
    normalized[dow] = {};
    const weekdayCount = daysPerWeekday[dow] || 1;
    for (let hour = 0; hour < 24; hour++) {
      const joins = Math.round((heatmapData[dow][hour].joins / weekdayCount) * 10) / 10;
      const leaves = Math.round((heatmapData[dow][hour].leaves / weekdayCount) * 10) / 10;
      normalized[dow][hour] = {
        messages: Math.round(heatmapData[dow][hour].messages / weekdayCount),
        voice: Math.round(heatmapData[dow][hour].voice / weekdayCount),
        active: Math.round(heatmapData[dow][hour].active / weekdayCount),
        joins,
        leaves,
        net: Math.round((joins - leaves) * 10) / 10,
      };
    }
  }

  return normalized;
};

