import { SanctionType } from '@prisma/client';
import { prismaRead } from '../../utils/db.js';
import { getWarnScore, countWarns } from '../moderation/sanctionService.js';
import { REMINDER_WEIGHT } from '../moderation/warnWeight.js';
import * as altAccountService from '../moderation/altAccountService.js';

/**
 * Statistiques de la fiche membre du dashboard (onglet Statistiques).
 *
 * Quatre blocs indépendants, calculés en parallèle :
 *   - activity : quand le membre parle (heatmap heure × jour, tendance, régularité)
 *   - risk     : score de warn pondéré, historique et récidive
 *   - social   : où il parle et avec qui
 *   - ranking  : sa position par rapport au reste du serveur
 *
 * Les messages viennent de MessageLog (contenu réel, nécessite le logging activé) ;
 * les totaux et le classement viennent de MemberProfile / MemberDailyStat, qui sont
 * toujours alimentés même sans logging.
 */

export type MemberActivityInsights = {
  /** 7 lignes (lundi=0) × 24 colonnes, nombre de messages par créneau. */
  heatmap: number[][];
  heatmapTotal: number;
  peakHour: number | null;
  peakWeekday: number | null;
  dailyTrend: Array<{ dateKey: string; messages: number; voiceMinutes: number }>;
  activeDays: number;
  currentStreak: number;
  longestStreak: number;
  totalMessages: number;
  totalVoiceMinutes: number;
};

export type MemberRiskInsights = {
  warnCount: number;
  warnScore: number;
  weightingEnabled: boolean;
  /** Score de risque 0-100, dérivé du score de warn et des sanctions lourdes. */
  riskLevel: number;
  riskLabel: 'faible' | 'modéré' | 'élevé' | 'critique';
  guildAverageWarnScore: number;
  sanctionsByType: Record<string, number>;
  /** Sanctions par mois sur 12 mois, pour la courbe de récidive. */
  timeline: Array<{ monthKey: string; count: number }>;
  daysSinceLastSanction: number | null;
  isRepeatOffender: boolean;
};

export type MemberSocialInsights = {
  topChannels: Array<{ channelId: string; channelName: string; count: number; share: number }>;
  topInterlocutors: Array<{
    userId: string;
    userTag: string | null;
    avatarUrl: string | null;
    mentions: number;
    replies: number;
    total: number;
  }>;
  mentionsSent: number;
  repliesSent: number;
};

export type MemberRankingInsights = {
  totalRankedMembers: number;
  messages: MemberRankEntry;
  voice: MemberRankEntry;
};

export type MemberRankEntry = {
  value: number;
  rank: number | null;
  percentile: number | null;
  guildAverage: number;
  /** Variation en % entre la première et la seconde moitié de la période. */
  trend: number | null;
};

export type MemberInsights = {
  userId: string;
  period: number;
  /** Fuseau dans lequel la heatmap et l'heure de pointe ont ete calculees. */
  timezone: string;
  loggingEnabled: boolean;
  activity: MemberActivityInsights;
  risk: MemberRiskInsights;
  social: MemberSocialInsights;
  ranking: MemberRankingInsights;
};

const MS_PER_DAY = 24 * 60 * 60 * 1000;

function riskLabelFor(level: number): MemberRiskInsights['riskLabel'] {
  if (level >= 75) return 'critique';
  if (level >= 50) return 'élevé';
  if (level >= 25) return 'modéré';
  return 'faible';
}

async function computeRisk(guildId: string, userId: string, userIds: string[]): Promise<MemberRiskInsights> {
  const twelveMonthsAgo = new Date();
  // Le jour d'abord : reculer de 11 mois depuis un 31 déborde sur le mois suivant.
  twelveMonthsAgo.setDate(1);
  twelveMonthsAgo.setMonth(twelveMonthsAgo.getMonth() - 11);
  twelveMonthsAgo.setHours(0, 0, 0, 0);

  const [guildConfig, warnCount, warnScore, sanctions, guildWarnAggregate, guildSanctionedMembers] = await Promise.all([
    prismaRead.guild.findUnique({ where: { id: guildId }, select: { warnWeightingEnabled: true } }),
    countWarns(guildId, userId, userIds),
    getWarnScore(guildId, userId, userIds),
    prismaRead.sanction.findMany({
      where: { guildId, targetUserId: { in: userIds } },
      select: { type: true, createdAt: true },
      orderBy: { createdAt: 'desc' },
      take: 500,
    }),
    prismaRead.sanction.aggregate({
      where: { guildId, type: SanctionType.WARN, weight: { gt: REMINDER_WEIGHT } },
      _sum: { weight: true },
    }),
    prismaRead.sanction.findMany({
      where: { guildId, type: SanctionType.WARN, weight: { gt: REMINDER_WEIGHT } },
      select: { targetUserId: true },
      distinct: ['targetUserId'],
    }),
  ]);

  const sanctionsByType: Record<string, number> = {};
  for (const sanction of sanctions) {
    sanctionsByType[sanction.type] = (sanctionsByType[sanction.type] ?? 0) + 1;
  }

  const monthCounts = new Map<string, number>();
  for (let i = 0; i < 12; i += 1) {
    const month = new Date(twelveMonthsAgo);
    month.setMonth(month.getMonth() + i);
    monthCounts.set(`${month.getFullYear()}-${String(month.getMonth() + 1).padStart(2, '0')}`, 0);
  }
  for (const sanction of sanctions) {
    if (sanction.createdAt < twelveMonthsAgo) continue;
    const key = `${sanction.createdAt.getFullYear()}-${String(sanction.createdAt.getMonth() + 1).padStart(2, '0')}`;
    if (monthCounts.has(key)) monthCounts.set(key, (monthCounts.get(key) ?? 0) + 1);
  }

  const lastSanction = sanctions[0];
  const daysSinceLastSanction = lastSanction
    ? Math.floor((Date.now() - lastSanction.createdAt.getTime()) / MS_PER_DAY)
    : null;

  // Un warn vaut 12 points, une sanction lourde 25. Plafonné à 100 : au-delà, la
  // nuance n'apporte plus rien au modérateur, c'est déjà un dossier critique.
  const heavySanctions =
    (sanctionsByType[SanctionType.BAN] ?? 0) +
    (sanctionsByType[SanctionType.TEMP_BAN] ?? 0) +
    (sanctionsByType[SanctionType.KICK] ?? 0);
  const riskLevel = Math.min(100, Math.round(warnScore * 12 + heavySanctions * 25));

  const distinctWarned = guildSanctionedMembers.length;
  const guildAverageWarnScore = distinctWarned > 0
    ? Math.round(((guildWarnAggregate._sum.weight ?? 0) / distinctWarned) * 10) / 10
    : 0;

  return {
    warnCount,
    warnScore,
    weightingEnabled: guildConfig?.warnWeightingEnabled ?? false,
    riskLevel,
    riskLabel: riskLabelFor(riskLevel),
    guildAverageWarnScore,
    sanctionsByType,
    timeline: [...monthCounts.entries()].map(([monthKey, count]) => ({ monthKey, count })),
    daysSinceLastSanction,
    isRepeatOffender: sanctions.length >= 3,
  };
}

/** Score de risque seul (0-100), sans le reste des statistiques du membre. */
export async function getMemberRiskLevel(guildId: string, userId: string): Promise<number> {
  const linkedUserIds = await altAccountService.getAllLinkedUserIds(guildId, userId).catch(() => [] as string[]);
  const userIds = [...new Set([userId, ...linkedUserIds])];
  return (await computeRisk(guildId, userId, userIds)).riskLevel;
}
