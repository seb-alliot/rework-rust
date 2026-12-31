/**
 * Rôles d'activité : un rôle suit les membres qui dépassent un seuil de messages
 * ou de minutes vocales sur les N derniers jours.
 */
import { type Guild, type Role } from 'discord.js';
import prisma from '../../utils/db.js';
import { fetchAllMembers } from '../../utils/discord.js';
import { dangerousIn } from '../moderation/dangerousPermissions.js';
import { isAnalyticsCollectionEnabled } from '../analytics/analyticsConsent.js';
import { shiftDateKey } from '../analytics/dateKeys.js';

export type ActivityMetric = 'messages' | 'voice';
export interface ActivityRule {
  roleId: string;
  metric: ActivityMetric;
  threshold: number;
  periodDays: number;
  removeInactive: boolean;
}

export const MAX_ACTIVITY_ROLES = 25;
export function diffActivityRole(
  members: { id: string; bot: boolean; hasRole: boolean }[],
  qualified: ReadonlySet<string>,
  canRemove: boolean,
): { add: string[]; remove: string[] } {
  const add: string[] = [];
  const remove: string[] = [];
  for (const member of members) {
    if (member.bot) continue;
    if (qualified.has(member.id)) {
      if (!member.hasRole) add.push(member.id);
    } else if (member.hasRole && canRemove) {
      remove.push(member.id);
    }
  }
  return { add, remove };
}

/** Rôle que le bot peut distribuer tout seul sans risque. */
export function isSafeActivityRole(role: Role): boolean {
  return role.id !== role.guild.id && !role.managed && role.editable && dangerousIn(role.permissions).length === 0;
}

export async function computeActivityRole(guild: Guild, rule: ActivityRule) {
  if (!(await isAnalyticsCollectionEnabled(guild.id))) return { add: [], remove: [] };
  const since = shiftDateKey(-(rule.periodDays - 1));
  const field = rule.metric === 'voice' ? 'voiceMinutes' : 'messagesCount';
  const [totals, oldest, members] = await Promise.all([
    prisma.memberDailyStat.groupBy({
      by: ['userId'],
      where: { guildId: guild.id, dateKey: { gte: since } },
      _sum: { messagesCount: true, voiceMinutes: true },
    }),
    prisma.guildDailyStat.findFirst({ where: { guildId: guild.id }, orderBy: { dateKey: 'asc' }, select: { dateKey: true } }),
    fetchAllMembers(guild),
  ]);
  const qualified = new Set(totals.filter((row) => (row._sum[field] ?? 0) >= rule.threshold).map((row) => row.userId));
  // Retirer exige des données couvrant toute la période : un bot fraîchement ajouté
  // (ou des stats vides) dépouillerait sinon tous les porteurs du rôle.
  const canRemove = rule.removeInactive && totals.length > 0 && Boolean(oldest && oldest.dateKey <= since);
  return diffActivityRole(
    members.map((member) => ({ id: member.id, bot: member.user.bot, hasRole: member.roles.cache.has(rule.roleId) })),
    qualified,
    canRemove,
  );
}
