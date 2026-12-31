/**
 * Saisons de leveling : un classement de l'XP gagnée sur une période.
 *
 * Lecture seule : le bot Rust ouvre, clôture et récompense
 * (`rework-rust/src/guild/progression/leveling/ranked_seasons`). Le classement
 * d'une saison en cours est l'XP actuelle moins le relevé d'ouverture
 * (`SeasonBaseline`), celui d'une saison terminée est figé (`SeasonSnapshot`).
 */
import type { Guild } from 'discord.js';
import type { Prisma } from '@prisma/client';
import {
  readSeasonRewardOutcomes,
  readSeasonStats,
  readStoredSeasonRewards,
  readStoredSeasonTiers,
} from '@kotbo/shared';
import { prismaRead } from '../../utils/db.js';
import { toDateKey } from '../analytics/dateKeys.js';
import { getCachedGuild } from '../../utils/cache.js';

type Db = Pick<Prisma.TransactionClient, '$queryRaw' | 'memberDailyStat'>;

export interface SeasonStanding {
  userId: string;
  rank: number;
  /** XP gagnée pendant la saison. */
  xp: number;
  level: number;
  messagesCount: number;
  voiceMinutes: number;
}

async function getAllSeasons(guildId: string) {
  return prismaRead.levelingSeason.findMany({
    where: { guildId },
    orderBy: { number: 'desc' },
    include: { _count: { select: { snapshots: true } } },
  });
}

/**
 * Membres sur la liste noire de progression : sans classement ni récompense.
 * Sans serveur sous la main, seuls les membres listés un à un sont connus ;
 * avec lui, les porteurs des rôles listés en cache s'y ajoutent.
 */
async function excludedFromSeason(guildId: string, guild: Guild | null): Promise<string[]> {
  const config = await getCachedGuild(guildId).catch(() => null);
  const excluded = new Set(config?.progressionBlacklistUserIds ?? []);
  const roleIds = config?.progressionBlacklistRoleIds ?? [];
  if (guild && roleIds.length > 0) {
    for (const roleId of roleIds) {
      for (const memberId of guild.roles.cache.get(roleId)?.members.keys() ?? []) excluded.add(memberId);
    }
  }
  return [...excluded];
}

/** Classement en cours : XP actuelle moins le relevé d'ouverture, 0 sans relevé. */
async function liveStandings(
  db: Db,
  guildId: string,
  seasonId: string,
  limit: number,
  period: { start: Date; end: Date },
  excluded: string[],
): Promise<SeasonStanding[]> {
  const rows = await db.$queryRaw<Array<{ userId: string; level: number; seasonXp: number }>>`
    SELECT ml."userId", ml."level", (ml."xp" - COALESCE(b."xp", 0))::int AS "seasonXp"
    FROM "member_levels" ml
    LEFT JOIN "season_baselines" b ON b."seasonId" = ${seasonId} AND b."userId" = ml."userId"
    WHERE ml."guildId" = ${guildId} AND ml."xp" > COALESCE(b."xp", 0)
      AND NOT (ml."userId" = ANY(${excluded}::text[]))
    ORDER BY "seasonXp" DESC, ml."userId" ASC
    LIMIT ${limit}`;

  const activity = await seasonActivity(db, guildId, rows.map((row) => row.userId), period.start, period.end);
  return rows.map((row, index) => ({
    userId: row.userId,
    rank: index + 1,
    xp: row.seasonXp,
    level: row.level,
    messagesCount: activity.get(row.userId)?.messagesCount ?? 0,
    voiceMinutes: activity.get(row.userId)?.voiceMinutes ?? 0,
  }));
}

/** Messages et minutes de voix sur les jours de la saison (jours UTC des statistiques). */
async function seasonActivity(db: Db, guildId: string, userIds: string[], start: Date, end: Date) {
  const activity = new Map<string, { messagesCount: number; voiceMinutes: number }>();
  if (userIds.length === 0) return activity;

  const rows = await db.memberDailyStat.groupBy({
    by: ['userId'],
    where: { guildId, userId: { in: userIds }, dateKey: { gte: toDateKey(start), lte: toDateKey(end) } },
    _sum: { messagesCount: true, voiceMinutes: true },
  });
  for (const row of rows) {
    activity.set(row.userId, { messagesCount: row._sum.messagesCount ?? 0, voiceMinutes: row._sum.voiceMinutes ?? 0 });
  }
  return activity;
}

/**
 * Saison en cours : calculé à la volée. Terminée : le classement figé.
 * Le serveur sert à écarter les porteurs des rôles de la liste noire, comme le
 * fera la clôture ; sans lui, un membre écarté par son rôle paraîtrait classé
 * jusqu'à la fin puis disparaîtrait au moment des récompenses.
 */
export async function getSeasonLeaderboard(guildId: string, seasonId: string, limit: number, guild: Guild | null): Promise<SeasonStanding[]> {
  const season = await prismaRead.levelingSeason.findFirst({
    where: { id: seasonId, guildId },
    select: { status: true, startDate: true, endDate: true },
  });
  if (!season) return [];

  if (season.status === 'ACTIVE') {
    return liveStandings(prismaRead, guildId, seasonId, limit, { start: season.startDate, end: new Date() }, await excludedFromSeason(guildId, guild));
  }

  const snapshots = await prismaRead.seasonSnapshot.findMany({
    where: { guildId, seasonId },
    orderBy: { rank: 'asc' },
    take: limit,
  });
  return snapshots.map(({ userId, rank, xp, level, messagesCount, voiceMinutes }) => ({ userId, rank, xp, level, messagesCount, voiceMinutes }));
}

/** Participants (au moins 1 XP gagnée) et XP gagnée au total depuis l'ouverture. */
async function liveSeasonTotals(db: Db, guildId: string, seasonId: string, excluded: string[]): Promise<{ participants: number; totalXp: number }> {
  const [row] = await db.$queryRaw<Array<{ participants: number; totalXp: bigint | null }>>`
    SELECT COUNT(*)::int AS "participants", SUM(ml."xp" - COALESCE(b."xp", 0))::bigint AS "totalXp"
    FROM "member_levels" ml
    LEFT JOIN "season_baselines" b ON b."seasonId" = ${seasonId} AND b."userId" = ml."userId"
    WHERE ml."guildId" = ${guildId} AND ml."xp" > COALESCE(b."xp", 0)
      AND NOT (ml."userId" = ANY(${excluded}::text[]))`;
  return { participants: row?.participants ?? 0, totalXp: Number(row?.totalXp ?? 0) };
}

export async function getSeasonsDashboardData(guildId: string, guild: Guild | null) {
  const [seasons, activeSeason] = await Promise.all([
    getAllSeasons(guildId),
    prismaRead.levelingSeason.findFirst({ where: { guildId, status: 'ACTIVE' } }),
  ]);

  const [activeLeaderboard, activeTotals] = activeSeason
    ? await Promise.all([
      getSeasonLeaderboard(guildId, activeSeason.id, 20, guild),
      excludedFromSeason(guildId, guild).then((excluded) => liveSeasonTotals(prismaRead, guildId, activeSeason.id, excluded)),
    ])
    : [[], null];

  const readable = <T extends { rewards: unknown; tiers: unknown; grantedRewards: unknown; stats: unknown }>(season: T) => ({
    ...season,
    rewards: readStoredSeasonRewards(season.rewards),
    tiers: readStoredSeasonTiers(season.tiers),
    grantedRewards: readSeasonRewardOutcomes(season.grantedRewards),
    stats: readSeasonStats(season.stats),
  });

  return {
    seasons: seasons.map(readable),
    activeSeason: activeSeason ? readable(activeSeason) : null,
    activeLeaderboard,
    activeTotals,
  };
}
