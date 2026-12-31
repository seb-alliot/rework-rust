import type { Sanction } from '@prisma/client';
import { EmbedBuilder, Guild, GuildMember, type Client } from 'discord.js';
import { SanctionStatus, SanctionType } from '@prisma/client';
import { kotboEventBus } from '@kotbo/core';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';
import { queueAuditLog } from '../../utils/auditLogger.js';
import { COLORS } from '../../utils/embeds.js';
import { notifyDashboardSanctionReportRequired } from '../../api/dashboardApi.js';
import { broadcastDashboardStateChange } from '../../api/shared/sharding.js';
import { notify, notifyMany } from '../notifications/notifyService.js';
import { propagateToLinkedAccounts } from './linkedSanctionService.js';
import { archiveScoreFilter } from './sanctionArchiveService.js';
import { LocalizedError } from '../../utils/userFacingError.js';
import * as m from '../../lib/paraglide/messages.js';
import { attachSanctionToJail, imprison, type JailSource } from './jailService.js';
import { REMINDER_WEIGHT, normalizeWarnWeight } from './warnWeight.js';
import { resolveGuildLocale, type BotLocale } from '../../utils/i18n.js';

const MAX_DISCORD_TIMEOUT_MS = 27 * 24 * 60 * 60 * 1000;
const RENEWAL_BUFFER_MS = 60 * 1000;
const SANCTION_DEDUPE_WINDOW_MS = 30 * 1000;
/** Action annexe ratée : la sanction tient, mais l'échec laisse une trace. */
const logFailure = (action: string, ref: string) => (error: unknown): null => {
  logger.warn('Sanctions', `${action} impossible (${ref}): ${String(error)}`);
  return null;
};

type Actor = {
  id: string;
  tag: string;
};

type Target = {
  id: string;
  tag: string;
};

async function touchSanctionTargetIdentity(params: { guildId: string; userId: string; userTag: string }): Promise<void> {
  // Le tag reste la seule identité disponible ici : on en tire aussi le pseudo,
  // sans quoi le profil créé s'affiche en « Utilisateur inconnu » dans la liste
  // des membres. Les tags hérités portent encore un discriminant `#0000`.
  const username = params.userTag.split('#')[0] || null;

  await prisma.memberProfile.upsert({
    where: {
      guildId_userId: {
        guildId: params.guildId,
        userId: params.userId,
      },
    },
    create: {
      guildId: params.guildId,
      userId: params.userId,
      userTag: params.userTag,
      username,
      lastSeenAt: new Date(),
    },
    update: {
      userTag: params.userTag,
      lastSeenAt: new Date(),
    },
  });
}

/**
 * Annonce la sanction sur le bus.
 *
 * N'est appelée que pour une sanction prononcée maintenant : la reprise d'un
 * historique (`registerImportedSanction`) rejouerait des mois de modération
 * auprès des abonnés, workflows compris.
 */
function publishSanctionApplied(sanction: Sanction): void {
  kotboEventBus.publish('sanction:applied', {
    guildId: sanction.guildId,
    targetId: sanction.targetUserId,
    targetTag: sanction.targetTag ?? '',
    moderatorId: sanction.moderatorUserId,
    moderatorTag: sanction.moderatorTag ?? '',
    type: sanction.type,
    reason: sanction.reason,
    duration: sanction.durationSeconds,
    sanctionId: sanction.id,
    timestamp: Date.now(),
  });
  broadcastDashboardStateChange(sanction.guildId, 'sanctions_updated');
}

function getDateKey(date = new Date()): string {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;
}

async function incrementModerationStats(guildId: string, type: SanctionType): Promise<void> {
  const dateKey = getDateKey();
  const updateData: Record<string, unknown> = { sanctionsCount: { increment: 1 } };

  if (type === SanctionType.WARN) updateData.warnsCount = { increment: 1 };
  else if (type === SanctionType.KICK) updateData.kicksCount = { increment: 1 };
  else if (type === SanctionType.TIMEOUT) updateData.timeoutsCount = { increment: 1 };
  else if (type === SanctionType.BAN || type === SanctionType.TEMP_BAN || type === SanctionType.SOFTBAN) updateData.bansCount = { increment: 1 };

  await prisma.guildDailyStat.upsert({
    where: { guildId_dateKey: { guildId, dateKey } },
    create: {
      guildId,
      dateKey,
      sanctionsCount: 1,
      warnsCount: type === SanctionType.WARN ? 1 : 0,
      kicksCount: type === SanctionType.KICK ? 1 : 0,
      timeoutsCount: type === SanctionType.TIMEOUT ? 1 : 0,
      bansCount: (type === SanctionType.BAN || type === SanctionType.TEMP_BAN || type === SanctionType.SOFTBAN) ? 1 : 0,
    },
    update: updateData,
  }).catch((error) => {
    logger.warn('Analytics', `Guild moderation stat error: ${String(error)}`);
  });
}

export function formatDurationFr(durationMs: number, locale: BotLocale = 'fr'): string {
  const o = { locale };
  const totalSeconds = Math.max(1, Math.floor(durationMs / 1000));
  const days = Math.floor(totalSeconds / 86400);
  const hours = Math.floor((totalSeconds % 86400) / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;

  const parts: string[] = [];
  if (days > 0) parts.push(days > 1 ? m.y5_sanctionService_day_many({ count: days }, o) : m.y5_sanctionService_day_one({ count: days }, o));
  if (hours > 0) parts.push(hours > 1 ? m.y5_sanctionService_hour_many({ count: hours }, o) : m.y5_sanctionService_hour_one({ count: hours }, o));
  if (minutes > 0) parts.push(minutes > 1 ? m.y5_sanctionService_minute_many({ count: minutes }, o) : m.y5_sanctionService_minute_one({ count: minutes }, o));
  if (seconds > 0 && parts.length === 0) parts.push(seconds > 1 ? m.y5_sanctionService_second_many({ count: seconds }, o) : m.y5_sanctionService_second_one({ count: seconds }, o));

  return parts.join(' ');
}

function buildActionReason(reason: string, moderatorTag: string, locale: BotLocale): string {
  const base = reason.trim().slice(0, 350);
  return m.y5_sanctionService_action_reason({ reason: base, moderator: moderatorTag }, { locale });
}

function nextRenewalAt(now: Date, chunkMs: number): Date {
  const next = new Date(now.getTime() + chunkMs - RENEWAL_BUFFER_MS);
  if (next <= now) {
    return new Date(now.getTime() + 1000);
  }
  return next;
}

async function applyTimeoutChunk(member: GuildMember, durationMs: number, reason: string): Promise<void> {
  const safeMs = Math.max(1000, Math.min(durationMs, MAX_DISCORD_TIMEOUT_MS));
  await member.timeout(safeMs, reason);
}

async function findRecentSanction(params: {
  guildId: string;
  type: SanctionType;
  targetUserId: string;
  moderatorUserId: string;
}) {
  return prisma.sanction.findFirst({
    where: {
      guildId: params.guildId,
      type: params.type,
      targetUserId: params.targetUserId,
      moderatorUserId: params.moderatorUserId,
      createdAt: { gte: new Date(Date.now() - SANCTION_DEDUPE_WINDOW_MS) },
    },
    orderBy: { createdAt: 'desc' },
  });
}

export function formatSanctionDurationLabel(seconds: number | null): string | null {
  if (!seconds) return null;

  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const parts: string[] = [];

  if (days) parts.push(`${days}j`);
  if (hours) parts.push(`${hours}h`);
  if (minutes) parts.push(`${minutes}m`);

  return parts.length > 0 ? parts.join(' ') : `${seconds}s`;
}

async function createAutomaticReport(params: SanctionReportReminderInput) {
  const staffPseudo = params.moderatorTag?.trim() || `Modérateur ${params.moderatorUserId}`;
  const memberPseudo = params.targetTag?.trim() || `Utilisateur ${params.targetUserId}`;
  const memberReference = params.targetUserId;
  const sanctionDurationLabel = formatSanctionDurationLabel(params.durationSeconds ?? null);
  const incidentAt = new Date();
  const brokenRules = JSON.stringify([]);
  const detailedReason = params.reason || 'Rapport créé automatiquement (rapports manuels désactivés).';

  await prisma.sanctionReport.create({
    data: {
      guildId: params.guildId,
      sanctionId: params.sanctionId,
      staffPseudo,
      incidentAt,
      memberPseudo,
      memberReference,
      sanctionType: params.sanctionType,
      sanctionDurationLabel,
      brokenRules,
      detailedReason,
      evidenceLinks: params.evidenceLinks || [],
      createdByUserId: params.moderatorUserId,
      createdByTag: params.moderatorTag,
    }
  });
}

type SanctionReportReminderInput = {
  guildId: string;
  sanctionId: string;
  sanctionType: SanctionType;
  targetTag: string | null;
  targetUserId: string;
  moderatorTag: string | null;
  moderatorUserId: string;
  durationSeconds?: number | null;
  reason?: string | null;
  evidenceLinks?: string[];
};

/**
 * Projette une sanction persistee vers la charge utile du rappel de rapport.
 *
 * Les six appels a `emitSanctionReportReminder` de ce fichier repetaient cette
 * meme projection champ par champ. `extras` couvre les seules variations
 * reelles entre les appels (la presence ou non de `evidenceLinks`).
 */
function reportReminderPayload(
  sanction: Sanction,
  extras: Partial<SanctionReportReminderInput> = {},
): SanctionReportReminderInput {
  return {
    guildId: sanction.guildId,
    sanctionId: sanction.id,
    sanctionType: sanction.type,
    targetTag: sanction.targetTag,
    targetUserId: sanction.targetUserId,
    moderatorTag: sanction.moderatorTag,
    moderatorUserId: sanction.moderatorUserId,
    durationSeconds: sanction.durationSeconds,
    reason: sanction.reason,
    ...extras,
  };
}

/**
 * Vrai si la cible de la sanction est un bot.
 *
 * On lit `MemberProfile.isBot`, renseigne par le scraper de membres : le
 * service n'a pas de client Discord sous la main, et la sanction ne stocke pas
 * la nature de sa cible. Un profil absent ou pas encore scrape repond `false`,
 * donc le rapport est produit comme avant - le repli va vers le comportement
 * historique plutot que vers un silence.
 */
async function isSanctionTargetBot(guildId: string, targetUserId: string): Promise<boolean> {
  try {
    const profile = await prisma.memberProfile.findUnique({
      where: { guildId_userId: { guildId, userId: targetUserId } },
      select: { isBot: true },
    });
    return profile?.isBot === true;
  } catch {
    return false;
  }
}

async function emitSanctionReportReminder(params: SanctionReportReminderInput) {
  try {
    // Vérifier si le module de sanctions et les rapports sont activés
    const { getOrCreateFeatureConfigs } = await import('../core/dashboardManagementService.js');
    const featureConfigs = await getOrCreateFeatureConfigs(params.guildId);
    const sanctionsFeature = featureConfigs.find((c) => c.featureKey === 'sanctions');
    const isModuleEnabled = sanctionsFeature ? sanctionsFeature.enabled : true;

    const guild = await prisma.guild.findUnique({
      where: { id: params.guildId },
      select: { sanctionReportEnabled: true, sanctionReportSkipBots: true }
    });

    // Sanction sur un bot : ni rappel, ni rapport automatique. Contrairement au
    // cas « rapports desactives » ci-dessous, on ne cree meme pas de brouillon -
    // il n'y a rien a documenter, et un rapport fantome pollue les statistiques.
    if (guild?.sanctionReportSkipBots && (await isSanctionTargetBot(params.guildId, params.targetUserId))) {
      return;
    }

    if (!isModuleEnabled || !guild?.sanctionReportEnabled) {
      // Rapports désactivés ou module inactif, on crée le rapport automatiquement en arrière-plan
      await createAutomaticReport(params).catch((err) => {
        logger.error('Sanctions', `Erreur lors de la création du rapport automatique pour la sanction ${params.sanctionId}:`, err);
      });
      return;
    }

    // Prefill draft report with matched rules and empty evidence links
    const sanction = await prisma.sanction.findUnique({
      where: { id: params.sanctionId },
      include: { sanctionTable: true }
    });
    const tableName = sanction?.sanctionTable?.name;

    const regulationRules = await prisma.guildRegulationArticle.findMany({
      where: { guildId: params.guildId }
    });

    const matchedRules: unknown[] = [];
    if (tableName) {
      const matchedRule = regulationRules.find(r => 
        r.title.toLowerCase().includes(tableName.toLowerCase()) ||
        tableName.toLowerCase().includes(r.title.toLowerCase())
      );
      if (matchedRule) {
        matchedRules.push({
          id: matchedRule.id,
          title: matchedRule.title,
          description: matchedRule.description || matchedRule.title
        });
      }
    }
    
    if (matchedRules.length === 0 && params.reason) {
      const matchedRule = regulationRules.find(r => 
        params.reason!.toLowerCase().includes(r.title.toLowerCase())
      );
      if (matchedRule) {
        matchedRules.push({
          id: matchedRule.id,
          title: matchedRule.title,
          description: matchedRule.description || matchedRule.title
        });
      }
    }

    if (matchedRules.length === 0) {
      matchedRules.push({
        id: 'auto_command',
        title: tableName || 'Infraction',
        description: params.reason || 'Sanction appliquée via la commande'
      });
    }

    const brokenRulesPayload = JSON.stringify(matchedRules);

    const existingReport = await prisma.sanctionReport.findFirst({
      where: { sanctionId: params.sanctionId }
    });

    if (!existingReport) {
      const staffPseudo = params.moderatorTag?.trim() || `Modérateur ${params.moderatorUserId}`;
      const memberPseudo = params.targetTag?.trim() || `Utilisateur ${params.targetUserId}`;
      const memberReference = params.targetUserId;
      const sanctionDurationLabel = formatSanctionDurationLabel(params.durationSeconds ?? null);
      const incidentAt = new Date();
      const detailedReason = params.reason || 'Rapport pré-rempli via la commande.';

      await prisma.sanctionReport.create({
        data: {
          guildId: params.guildId,
          sanctionId: params.sanctionId,
          staffPseudo,
          incidentAt,
          memberPseudo,
          memberReference,
          sanctionType: params.sanctionType,
          sanctionDurationLabel,
          brokenRules: brokenRulesPayload,
          detailedReason,
          evidenceLinks: params.evidenceLinks || [],
          createdByUserId: params.moderatorUserId,
          createdByTag: params.moderatorTag,
        }
      });
    }

    // Notification temps réel (WS)
    await notifyDashboardSanctionReportRequired({
      guildId: params.guildId,
      sanctionId: params.sanctionId,
      sanctionType: params.sanctionType,
      targetTag: params.targetTag ?? `Utilisateur ${params.targetUserId}`,
      moderatorTag: params.moderatorTag ?? `Modérateur ${params.moderatorUserId}`,
    });

    // Notification persistante (Inbox)
    const o = { locale: await resolveGuildLocale(params.guildId) };
    await notify({
      guildId: params.guildId,
      userId: params.moderatorUserId,
      kind: 'moderation.sanction_report_required',
      title: m.y5_sanctionService_report_required_title({}, o),
      message: m.y5_sanctionService_report_required_body({ target: params.targetTag || params.targetUserId }, o),
      severity: 'WARNING',
      link: `/security/sanctions?sanction=${encodeURIComponent(params.sanctionId)}`,
      data: { sanctionId: params.sanctionId },
    }).catch(logFailure('Notification du rapport requis', params.sanctionId));

  } catch (error) {
    logger.warn(
      'Sanctions',
      `Notification dashboard/création brouillon impossible pour la sanction ${params.sanctionId}: ${error instanceof Error ? error.message : 'erreur inconnue'}`,
    );
  }
}

type SanctionNotificationInput = Pick<
  Sanction,
  'type' | 'targetUserId' | 'targetTag' | 'moderatorTag' | 'moderatorUserId' | 'reason'
> & Partial<Pick<Sanction, 'guildId' | 'durationSeconds' | 'expiresAt'>>;

async function resolveStaffToNotify(guildId: string, sanction: SanctionNotificationInput): Promise<Set<string>> {
  const userIdsToNotify = new Set<string>();

  if (sanction.targetUserId) {
    const targetStaff = await prisma.staffMember.findUnique({
      where: { guildId_userId: { guildId, userId: sanction.targetUserId } }
    });

    if (targetStaff) {
      const grades = await prisma.staffMemberHierarchyGrade.findMany({
        where: { staffMemberId: targetStaff.id },
        include: {
          hierarchy: true
        }
      });

      for (const hGrade of grades) {
        const headUserId = hGrade.hierarchy.responsableUserId;
        if (headUserId) {
          userIdsToNotify.add(headUserId);
        }
      }
    }
  }

  // Éviter de notifier la cible elle-même (elle reçoit déjà un message d'avertissement séparé)
  if (sanction.targetUserId) {
    userIdsToNotify.delete(sanction.targetUserId);
  }

  // Éviter de notifier le modérateur lui-même de sa propre sanction (doublon avec le rappel de rapport)
  if (sanction.moderatorUserId) {
    userIdsToNotify.delete(sanction.moderatorUserId);
  }

  return userIdsToNotify;
}

function sanctionTypeLabel(type: string, locale: BotLocale): string {
  const o = { locale };
  return {
    WARN: m.y5_sanctionService_type_warn({}, o),
    KICK: m.y5_sanctionService_type_kick({}, o),
    TIMEOUT: m.y5_sanctionService_type_timeout({}, o),
    TEMP_BAN: m.y5_sanctionService_type_temp_ban({}, o),
    BAN: m.y5_sanctionService_type_ban({}, o),
    SOFTBAN: m.y5_sanctionService_type_softban({}, o),
    JAIL: m.y5_sanctionService_type_jail({}, o),
  }[type] || m.y5_sanctionService_type_other({}, o);
}

async function notifyStaffOfSanction(guildId: string, sanction: SanctionNotificationInput) {
  const userIdsToNotify = await resolveStaffToNotify(guildId, sanction);
  const o = { locale: await resolveGuildLocale(guildId) };
  const typeLabel = sanctionTypeLabel(sanction.type, o.locale);

  await notifyMany(userIdsToNotify, {
    guildId,
    kind: 'moderation.sanction_applied',
    title: m.y5_sanctionService_staff_title({ type: typeLabel, target: String(sanction.targetTag) }, o),
    message: m.y5_sanctionService_staff_body({ moderator: String(sanction.moderatorTag), type: typeLabel.toLowerCase(), target: String(sanction.targetTag), reason: sanction.reason }, o),
    severity: sanction.type === 'BAN' || sanction.type === 'TEMP_BAN' ? 'ERROR' : 'WARNING',
    link: `/members/${sanction.targetUserId}`,
    actorId: sanction.moderatorUserId,
  });
}

/**
 * Notifie le staff une seule fois pour une sanction propagée sur plusieurs comptes liés (DC),
 * au lieu d'une notification par compte synchronisé (cf. linkedSanctionService.propagateToLinkedAccounts).
 */
export async function notifyStaffOfSyncedSanction(
  guildId: string,
  originalSanction: SanctionNotificationInput,
  syncedTargetTags: string[],
) {
  if (syncedTargetTags.length === 0) return;

  const userIdsToNotify = await resolveStaffToNotify(guildId, originalSanction);
  const o = { locale: await resolveGuildLocale(guildId) };
  const typeLabel = sanctionTypeLabel(originalSanction.type, o.locale);
  const othersList = syncedTargetTags.join(', ');

  await notifyMany(userIdsToNotify, {
    guildId,
    kind: 'moderation.sanction_applied',
    title: m.y5_sanctionService_synced_title({ type: typeLabel, target: String(originalSanction.targetTag) }, o),
    message: m.y5_sanctionService_synced_body({ moderator: String(originalSanction.moderatorTag), type: typeLabel.toLowerCase(), target: String(originalSanction.targetTag), reason: originalSanction.reason, count: syncedTargetTags.length, others: othersList }, o),
    severity: originalSanction.type === 'BAN' || originalSanction.type === 'TEMP_BAN' ? 'ERROR' : 'WARNING',
    link: `/members/${originalSanction.targetUserId}`,
    actorId: originalSanction.moderatorUserId,
  });
}

async function propagateSanction(client: Client, originalGuildId: string, sanction: SanctionNotificationInput) {
  const originalGuild = await prisma.guild.findUnique({
    where: { id: originalGuildId },
    select: { propagateSanctions: true }
  });

  if (!originalGuild?.propagateSanctions) return;

  const sourceName = client.guilds.cache.get(originalGuildId)?.name ?? originalGuildId;

  const otherGuilds = await prisma.guild.findMany({
    where: {
      id: { not: originalGuildId },
      sanctionSyncEnabled: true,
      sanctionAlertChannelId: { not: null }
    }
  });

  for (const guildConfig of otherGuilds) {
    try {
      const guild = client.guilds.cache.get(guildConfig.id) || await client.guilds.fetch(guildConfig.id).catch(() => null);
      if (!guild) continue;

      const channel = guild.channels.cache.get(guildConfig.sanctionAlertChannelId!) || await guild.channels.fetch(guildConfig.sanctionAlertChannelId!).catch(() => null);
      if (!channel || !('send' in channel)) continue;

      const o = { locale: await resolveGuildLocale(guildConfig.id, guild.preferredLocale) };
      const typeLabel = sanctionTypeLabel(sanction.type, o.locale);

      const embed = new EmbedBuilder()
        .setColor(COLORS.warning)
        .setTitle(m.y5_sanctionService_propagation_title({}, o))
        .setDescription(m.y5_sanctionService_propagation_desc({}, o))
        .addFields(
          { name: m.y5_sanctionService_field_user({}, o), value: `${sanction.targetTag} (<@${sanction.targetUserId}>)`, inline: true },
          { name: m.y5_sanctionService_field_type({}, o), value: typeLabel, inline: true },
          { name: m.y5_sanctionService_field_reason({}, o), value: sanction.reason || m.y5_sanctionService_no_reason({}, o), inline: false },
          { name: m.y5_sanctionService_field_source({}, o), value: sourceName, inline: true }
        )
        .setTimestamp();

      await channel.send({ embeds: [embed], allowedMentions: { parse: [] } });
    } catch (err) {
      logger.warn('Sanctions', `Propagation de la sanction au serveur ${guildConfig.id} impossible: ${String(err)}`);
    }
  }
}

/**
 * Envoie au membre le DM « tu peux contester » quand le module Appels l'active
 * pour ce type. Reserve aux sanctions ou le membre reste joignable (warn,
 * timeout) : pour un kick ou un ban, le DM doit partir avant l'action.
 */
function notifyAppealableSanction(client: Client | undefined, sanction: Sanction): void {
  if (!client) return;
  void (async () => {
    const { sendSanctionAppealDM } = await import('./banAppealService.js');
    await sendSanctionAppealDM(client, sanction.guildId, {
      id: sanction.id,
      targetUserId: sanction.targetUserId,
      type: sanction.type,
      reason: sanction.reason,
    });
  })().catch(logFailure('Message de contestation', sanction.id));
}

export async function registerWarnSanction(params: {
  guildId: string;
  target: Target;
  moderator: Actor;
  reason: string;
  client?: Client;
  isSync?: boolean;
  evidenceLinks?: string[];
  /** Sanction de groupe (comptes liés) à laquelle cette copie appartient. */
  groupId?: string;
  /** Poids du warn (1 = léger, 2 = normal, 3 = grave). Utilisé par le score pondéré. */
  weight?: number;
}) {
  const existing = await findRecentSanction({
    guildId: params.guildId,
    type: SanctionType.WARN,
    targetUserId: params.target.id,
    moderatorUserId: params.moderator.id,
  });

  if (existing) return existing;

  const sanction = await prisma.sanction.create({
    data: {
      guildId: params.guildId,
      type: SanctionType.WARN,
      status: SanctionStatus.RESOLVED,
      targetUserId: params.target.id,
      targetTag: params.target.tag,
      moderatorUserId: params.moderator.id,
      moderatorTag: params.moderator.tag,
      reason: params.reason,
      groupId: params.groupId,
      weight: normalizeWarnWeight(params.weight),
      resolvedAt: new Date(),
      resolutionNote: 'Avertissement enregistré.'
    }
  });

  queueAuditLog({
    guildId: params.guildId,
    user: `${params.moderator.tag} (${params.moderator.id})`,
    action: 'Sanction - Avertissement',
    context: `${params.target.tag} (${params.target.id})`,
    module: 'Modération',
    eventType: 'Discord',
    details: `Type: Avertissement | Cible: ${params.target.tag} (${params.target.id}) | Modérateur: ${params.moderator.tag} | Raison: ${params.reason}`,
  });

  publishSanctionApplied(sanction);

  void incrementModerationStats(params.guildId, SanctionType.WARN).catch(() => null);

  void touchSanctionTargetIdentity({
    guildId: params.guildId,
    userId: params.target.id,
    userTag: params.target.tag,
  }).catch(logFailure('Mise à jour du profil ciblé', sanction.id));

  await emitSanctionReportReminder(
    reportReminderPayload(sanction, { evidenceLinks: params.evidenceLinks }),
  ).catch(logFailure('Rappel de rapport', sanction.id));

  if (!params.isSync) {
    void notifyStaffOfSanction(params.guildId, sanction).catch(logFailure('Alerte du staff', sanction.id));
  }

  // Notifier l'utilisateur concerné (si profil existant)
  const o = { locale: await resolveGuildLocale(params.guildId, params.client?.guilds.cache.get(params.guildId)?.preferredLocale) };
  await notify({
    guildId: params.guildId,
    userId: params.target.id,
    kind: 'moderation.warning_received',
    title: m.y5_sanctionService_warn_title({}, o),
    message: m.y5_sanctionService_warn_body({ reason: params.reason }, o),
    severity: 'WARNING',
    link: '/profile',
    actorId: params.moderator.id,
  }).catch(logFailure('Notification du membre', sanction.id));

  if (params.client && !params.isSync) {
    void propagateSanction(params.client, params.guildId, sanction).catch(logFailure('Propagation aux autres serveurs', sanction.id));
    void propagateToLinkedAccounts({ client: params.client, sanction, evidenceLinks: params.evidenceLinks })
      .catch(logFailure('Propagation aux comptes liés', sanction.id));

    // Déclencher la vérification automatique si le seuil de warns est atteint.
    // Centralisé ici pour couvrir tous les warns (commande, automod, tableaux…).
    // Import dynamique : verificationWarnThresholdService importe countWarns d'ici (dép. circulaire).
    void (async () => {
      const client = params.client!;
      const { checkAndTriggerVerificationThreshold } = await import('./verificationWarnThresholdService.js');
      const targetUser = await client.users.fetch(params.target.id).catch(() => null);
      if (!targetUser) return;
      const guild = await client.guilds.fetch(params.guildId).catch(() => null);
      const targetMember = guild ? await guild.members.fetch(params.target.id).catch(() => null) : null;
      await checkAndTriggerVerificationThreshold({
        client,
        guildId: params.guildId,
        targetUser,
        targetMember,
      });
    })().catch(logFailure('Vérification du seuil d\'avertissements', sanction.id));
  }

  if (!params.isSync) notifyAppealableSanction(params.client, sanction);

  return sanction;
}

export async function registerKickSanction(params: {
  guildId: string;
  target: Target;
  moderator: Actor;
  reason: string;
  client?: Client;
  isSync?: boolean;
  evidenceLinks?: string[];
  /** Sanction de groupe (comptes liés) à laquelle cette copie appartient. */
  groupId?: string;
}) {
  const existing = await findRecentSanction({
    guildId: params.guildId,
    type: SanctionType.KICK,
    targetUserId: params.target.id,
    moderatorUserId: params.moderator.id,
  });

  if (existing) return existing;

  const sanction = await prisma.sanction.create({
    data: {
      guildId: params.guildId,
      type: SanctionType.KICK,
      status: SanctionStatus.RESOLVED,
      targetUserId: params.target.id,
      targetTag: params.target.tag,
      moderatorUserId: params.moderator.id,
      moderatorTag: params.moderator.tag,
      reason: params.reason,
      groupId: params.groupId,
      resolvedAt: new Date(),
      resolutionNote: 'Exclusion exécutée.'
    }
  });

  queueAuditLog({
    guildId: params.guildId,
    user: `${params.moderator.tag} (${params.moderator.id})`,
    action: 'Sanction - Expulsion',
    context: `${params.target.tag} (${params.target.id})`,
    module: 'Modération',
    eventType: 'Discord',
    details: `Type: Expulsion | Cible: ${params.target.tag} (${params.target.id}) | Modérateur: ${params.moderator.tag} | Raison: ${params.reason}`,
  });

  publishSanctionApplied(sanction);

  void incrementModerationStats(params.guildId, SanctionType.KICK).catch(() => null);

  void touchSanctionTargetIdentity({
    guildId: params.guildId,
    userId: params.target.id,
    userTag: params.target.tag,
  }).catch(logFailure('Mise à jour du profil ciblé', sanction.id));

  await emitSanctionReportReminder(
    reportReminderPayload(sanction, { evidenceLinks: params.evidenceLinks }),
  );

  if (!params.isSync) {
    void notifyStaffOfSanction(params.guildId, sanction).catch(logFailure('Alerte du staff', sanction.id));
  }

  if (params.client && !params.isSync) {
    void propagateSanction(params.client, params.guildId, sanction).catch(logFailure('Propagation aux autres serveurs', sanction.id));
    void propagateToLinkedAccounts({ client: params.client, sanction, evidenceLinks: params.evidenceLinks })
      .catch(logFailure('Propagation aux comptes liés', sanction.id));
  }

  return sanction;
}

export async function registerBanSanction(params: {
  guildId: string;
  target: Target;
  moderator: Actor;
  reason: string;
  temporaryDurationMs?: number;
  client?: Client;
  isSync?: boolean;
  evidenceLinks?: string[];
  /** Sanction de groupe (comptes liés) à laquelle cette copie appartient. */
  groupId?: string;
}) {
  const isTemporary = Boolean(params.temporaryDurationMs && params.temporaryDurationMs > 0);
  const sanctionType = isTemporary ? SanctionType.TEMP_BAN : SanctionType.BAN;
  const existing = await findRecentSanction({
    guildId: params.guildId,
    type: sanctionType,
    targetUserId: params.target.id,
    moderatorUserId: params.moderator.id,
  });

  if (existing) return existing;

  const now = new Date();
  const expiresAt = isTemporary ? new Date(now.getTime() + (params.temporaryDurationMs as number)) : null;

  // Le dernier bannissement l'emporte : l'échéance d'un TEMP_BAN encore actif ne
  // doit pas débannir un membre rebanni depuis.
  await prisma.sanction.updateMany({
    where: {
      guildId: params.guildId,
      targetUserId: params.target.id,
      type: SanctionType.TEMP_BAN,
      status: SanctionStatus.ACTIVE,
    },
    data: {
      status: SanctionStatus.RESOLVED,
      resolvedAt: now,
      nextActionAt: null,
      resolutionNote: 'Clôturé par un nouveau bannissement du même membre.',
    },
  });

  const sanction = await prisma.sanction.create({
    data: {
      guildId: params.guildId,
      type: sanctionType,
      status: isTemporary ? SanctionStatus.ACTIVE : SanctionStatus.RESOLVED,
      targetUserId: params.target.id,
      targetTag: params.target.tag,
      moderatorUserId: params.moderator.id,
      moderatorTag: params.moderator.tag,
      reason: params.reason,
      groupId: params.groupId,
      durationSeconds: isTemporary ? Math.floor((params.temporaryDurationMs as number) / 1000) : null,
      expiresAt,
      nextActionAt: expiresAt,
      resolvedAt: isTemporary ? null : now,
      resolutionNote: isTemporary ? 'Bannissement temporaire actif.' : 'Bannissement définitif exécuté.'
    }
  });

  queueAuditLog({
    guildId: params.guildId,
    user: `${params.moderator.tag} (${params.moderator.id})`,
    action: isTemporary ? 'Sanction - Bannissement temporaire' : 'Sanction - Bannissement définitif',
    context: `${params.target.tag} (${params.target.id})`,
    module: 'Modération',
    eventType: 'Discord',
    details: `Type: ${isTemporary ? 'Bannissement temporaire' : 'Bannissement définitif'}${isTemporary ? ` | Durée: ${Math.floor(params.temporaryDurationMs! / 1000)}s` : ''} | Cible: ${params.target.tag} (${params.target.id}) | Modérateur: ${params.moderator.tag} | Raison: ${params.reason}`,
  });

  publishSanctionApplied(sanction);

  void incrementModerationStats(params.guildId, sanctionType).catch(() => null);

  void touchSanctionTargetIdentity({
    guildId: params.guildId,
    userId: params.target.id,
    userTag: params.target.tag,
  }).catch(logFailure('Mise à jour du profil ciblé', sanction.id));

  await emitSanctionReportReminder(
    reportReminderPayload(sanction, { evidenceLinks: params.evidenceLinks }),
  );

  if (!params.isSync) {
    void notifyStaffOfSanction(params.guildId, sanction).catch(logFailure('Alerte du staff', sanction.id));
  }

  if (params.client && !params.isSync) {
    void propagateSanction(params.client, params.guildId, sanction).catch(logFailure('Propagation aux autres serveurs', sanction.id));
    void propagateToLinkedAccounts({ client: params.client, sanction, evidenceLinks: params.evidenceLinks })
      .catch(logFailure('Propagation aux comptes liés', sanction.id));
  }

  return sanction;
}

export async function registerSoftbanSanction(params: {
  guildId: string;
  target: Target;
  moderator: Actor;
  reason: string;
  client?: Client;
  isSync?: boolean;
  evidenceLinks?: string[];
  /** Sanction de groupe (comptes liés) à laquelle cette copie appartient. */
  groupId?: string;
}) {
  const existing = await findRecentSanction({
    guildId: params.guildId,
    type: SanctionType.SOFTBAN,
    targetUserId: params.target.id,
    moderatorUserId: params.moderator.id,
  });

  if (existing) return existing;

  const sanction = await prisma.sanction.create({
    data: {
      guildId: params.guildId,
      type: SanctionType.SOFTBAN,
      status: SanctionStatus.RESOLVED,
      targetUserId: params.target.id,
      targetTag: params.target.tag,
      moderatorUserId: params.moderator.id,
      moderatorTag: params.moderator.tag,
      reason: params.reason,
      groupId: params.groupId,
      resolvedAt: new Date(),
      resolutionNote: 'Softban exécuté (ban puis déban immédiat).'
    }
  });

  queueAuditLog({
    guildId: params.guildId,
    user: `${params.moderator.tag} (${params.moderator.id})`,
    action: 'Sanction - Softban',
    context: `${params.target.tag} (${params.target.id})`,
    module: 'Modération',
    eventType: 'Discord',
    details: `Type: Softban | Cible: ${params.target.tag} (${params.target.id}) | Modérateur: ${params.moderator.tag} | Raison: ${params.reason}`,
  });

  publishSanctionApplied(sanction);

  void incrementModerationStats(params.guildId, SanctionType.SOFTBAN).catch(() => null);

  void touchSanctionTargetIdentity({
    guildId: params.guildId,
    userId: params.target.id,
    userTag: params.target.tag,
  }).catch(logFailure('Mise à jour du profil ciblé', sanction.id));

  await emitSanctionReportReminder(
    reportReminderPayload(sanction, { evidenceLinks: params.evidenceLinks }),
  );

  if (!params.isSync) {
    void notifyStaffOfSanction(params.guildId, sanction).catch(logFailure('Alerte du staff', sanction.id));
  }

  if (params.client && !params.isSync) {
    void propagateSanction(params.client, params.guildId, sanction).catch(logFailure('Propagation aux autres serveurs', sanction.id));
    void propagateToLinkedAccounts({ client: params.client, sanction, evidenceLinks: params.evidenceLinks })
      .catch(logFailure('Propagation aux comptes liés', sanction.id));
  }

  return sanction;
}

export async function registerTimeoutSanction(params: {
  guildId: string;
  target: Target;
  moderator: Actor;
  reason: string;
  durationMs: number;
  member: GuildMember;
  client?: Client;
  isSync?: boolean;
  evidenceLinks?: string[];
  /** Sanction de groupe (comptes liés) à laquelle cette copie appartient. */
  groupId?: string;
}) {
  const existing = await findRecentSanction({
    guildId: params.guildId,
    type: SanctionType.TIMEOUT,
    targetUserId: params.target.id,
    moderatorUserId: params.moderator.id,
  });

  if (existing) return existing;
  // Permission Exclure temporairement et hiérarchie vérifiées avant l'appel à Discord.
  if (!params.member.moderatable) throw new LocalizedError((locale) => m.b1_cannot_timeout_member({}, { locale }));

  const now = new Date();
  const expiresAt = new Date(now.getTime() + params.durationMs);
  const chunkMs = Math.min(params.durationMs, MAX_DISCORD_TIMEOUT_MS);

  await applyTimeoutChunk(params.member, chunkMs, buildActionReason(params.reason, params.moderator.tag, await resolveGuildLocale(params.guildId, params.member.guild.preferredLocale)));

  const sanction = await prisma.sanction.create({
    data: {
      guildId: params.guildId,
      type: SanctionType.TIMEOUT,
      status: SanctionStatus.ACTIVE,
      targetUserId: params.target.id,
      targetTag: params.target.tag,
      moderatorUserId: params.moderator.id,
      moderatorTag: params.moderator.tag,
      reason: params.reason,
      groupId: params.groupId,
      durationSeconds: Math.floor(params.durationMs / 1000),
      expiresAt,
      nextActionAt: nextRenewalAt(now, chunkMs),
      resolutionNote: 'Timeout actif.'
    }
  });

  queueAuditLog({
    guildId: params.guildId,
    user: `${params.moderator.tag} (${params.moderator.id})`,
    action: 'Sanction - Exclusion temporaire',
    context: `${params.target.tag} (${params.target.id})`,
    module: 'Modération',
    eventType: 'Discord',
    details: `Type: Exclusion temporaire | Durée: ${Math.floor(params.durationMs / 1000)}s | Cible: ${params.target.tag} (${params.target.id}) | Modérateur: ${params.moderator.tag} | Raison: ${params.reason}`,
  });

  publishSanctionApplied(sanction);

  void incrementModerationStats(params.guildId, SanctionType.TIMEOUT).catch(() => null);

  void touchSanctionTargetIdentity({
    guildId: params.guildId,
    userId: params.target.id,
    userTag: params.target.tag,
  }).catch(logFailure('Mise à jour du profil ciblé', sanction.id));

  await emitSanctionReportReminder(
    reportReminderPayload(sanction, { evidenceLinks: params.evidenceLinks }),
  );

  if (!params.isSync) {
    void notifyStaffOfSanction(params.guildId, sanction).catch(logFailure('Alerte du staff', sanction.id));
  }

  if (params.client && !params.isSync) {
    void propagateSanction(params.client, params.guildId, sanction).catch(logFailure('Propagation aux autres serveurs', sanction.id));
    void propagateToLinkedAccounts({ client: params.client, sanction, evidenceLinks: params.evidenceLinks })
      .catch(logFailure('Propagation aux comptes liés', sanction.id));
  }

  if (!params.isSync) notifyAppealableSanction(params.client, sanction);

  return sanction;
}

/**
 * Met un membre en quarantaine (rôle Jail) et l'inscrit à son casier.
 * `durationMs` null = quarantaine permanente, levée seulement à la main (ou à
 * la disparition de sa cause pour les sources SERVER_TAG et DISCORD_QUARANTINE).
 * Lève JailNotConfiguredError si le serveur n'a pas de rôle Jail.
 */
export async function registerJailSanction(params: {
  guildId: string;
  target: Target;
  moderator: Actor;
  reason: string;
  durationMs: number | null;
  member: GuildMember;
  source?: JailSource;
  client?: Client;
  evidenceLinks?: string[];
  isSync?: boolean;
  groupId?: string;
}) {
  const existing = await findRecentSanction({
    guildId: params.guildId,
    type: SanctionType.JAIL,
    targetUserId: params.target.id,
    moderatorUserId: params.moderator.id,
  });
  if (existing) return existing;

  const now = new Date();
  const expiresAt = params.durationMs ? new Date(now.getTime() + params.durationMs) : null;

  await imprison({
    member: params.member,
    source: params.source ?? 'MANUAL',
    reason: params.reason,
    releaseAt: expiresAt,
    auditReason: buildActionReason(params.reason, params.moderator.tag, await resolveGuildLocale(params.guildId)),
  });

  // Une quarantaine qui remplace la précédente clôt l'ancienne sanction : un
  // membre n'a qu'une ligne MemberJail, il ne doit avoir qu'un jail actif.
  await prisma.sanction.updateMany({
    where: { guildId: params.guildId, targetUserId: params.target.id, type: SanctionType.JAIL, status: SanctionStatus.ACTIVE },
    data: { status: SanctionStatus.RESOLVED, resolvedAt: now, resolutionNote: 'Remplacée par une nouvelle quarantaine.' },
  });

  const sanction = await prisma.sanction.create({
    data: {
      guildId: params.guildId,
      type: SanctionType.JAIL,
      status: SanctionStatus.ACTIVE,
      targetUserId: params.target.id,
      targetTag: params.target.tag,
      moderatorUserId: params.moderator.id,
      moderatorTag: params.moderator.tag,
      reason: params.reason,
      groupId: params.groupId,
      durationSeconds: params.durationMs ? Math.floor(params.durationMs / 1000) : null,
      expiresAt,
      resolutionNote: expiresAt ? 'Quarantaine active.' : 'Quarantaine permanente.',
    },
  });
  await attachSanctionToJail(params.guildId, params.target.id, sanction.id);

  queueAuditLog({
    guildId: params.guildId,
    user: `${params.moderator.tag} (${params.moderator.id})`,
    action: 'Sanction - Quarantaine (Jail)',
    context: `${params.target.tag} (${params.target.id})`,
    module: 'Modération',
    eventType: 'Discord',
    details: `Type: Jail | Durée: ${params.durationMs ? `${Math.floor(params.durationMs / 1000)}s` : 'permanente'} | Cible: ${params.target.tag} (${params.target.id}) | Modérateur: ${params.moderator.tag} | Raison: ${params.reason}`,
  });

  publishSanctionApplied(sanction);

  void touchSanctionTargetIdentity({
    guildId: params.guildId,
    userId: params.target.id,
    userTag: params.target.tag,
  }).catch(logFailure('Mise à jour du profil ciblé', sanction.id));

  await emitSanctionReportReminder(
    reportReminderPayload(sanction, { evidenceLinks: params.evidenceLinks }),
  );
  if (!params.isSync) {
    void notifyStaffOfSanction(params.guildId, sanction).catch(logFailure('Alerte du staff', sanction.id));
    notifyAppealableSanction(params.client, sanction);
  }
  // Seule une quarantaine décidée par le staff suit les comptes liés : celles
  // posées par un filtre (profil, tag, âge du compte) visent un compte précis.
  if (params.client && !params.isSync && (params.source ?? 'MANUAL') === 'MANUAL') {
    void propagateToLinkedAccounts({ client: params.client, sanction, evidenceLinks: params.evidenceLinks })
      .catch(logFailure('Propagation aux comptes liés', sanction.id));
  }

  return sanction;
}

function normalizeTargetUserIds(targetUserId: string, targetUserIds?: string[]): string[] {
  const ids = (targetUserIds && targetUserIds.length > 0 ? targetUserIds : [targetUserId])
    .map((id) => id.trim())
    .filter((id) => id.length > 0);

  return Array.from(new Set(ids));
}

function buildTargetUserWhere(targetUserId: string, targetUserIds?: string[]) {
  const ids = normalizeTargetUserIds(targetUserId, targetUserIds);
  return ids.length === 1 ? { targetUserId: ids[0] } : { targetUserId: { in: ids } };
}

/**
 * Compte les warns d'un membre. Les warns archivés sont exclus, sauf si la
 * guilde a activé `countArchivedInWarnScore` : archiver, c'est désactiver.
 */
export async function countWarns(guildId: string, targetUserId: string, targetUserIds?: string[]): Promise<number> {
  return prisma.sanction.count({
    where: {
      guildId,
      ...buildTargetUserWhere(targetUserId, targetUserIds),
      ...(await archiveScoreFilter(guildId)),
      type: SanctionType.WARN,
      weight: { gt: REMINDER_WEIGHT },
    }
  });
}

/** Poids des warns posés automatiquement (AutoMod, filtres) ; 0 = rappel. */
export async function getAutomodWarnWeight(guildId: string): Promise<number> {
  const guild = await prisma.guild.findUnique({ where: { id: guildId }, select: { automodWarnWeight: true } });
  return normalizeWarnWeight(guild?.automodWarnWeight);
}

/**
 * Score de warns d'un membre, pondération incluse si activée sur la guilde.
 *
 * - warnWeightingEnabled désactivé → compte brut (comportement historique).
 * - Activé → somme des poids (0 à 3) des warns encore « vivants » :
 *   si warnDecayDays est défini, seuls les warns plus récents que N jours comptent.
 *
 * Dans les deux cas les warns archivés sont écartés, à moins que la guilde
 * n'ait activé `countArchivedInWarnScore`.
 *
 * Les seuils existants (vérif auto, escalade) comparent ce score au même
 * nombre configuré : un seuil de 3 = 3 warns légers ou 1 warn grave.
 */
export async function getWarnScore(
  guildId: string,
  targetUserId: string,
  targetUserIds?: string[],
): Promise<number> {
  const guildConfig = await prisma.guild.findUnique({
    where: { id: guildId },
    select: { warnWeightingEnabled: true, warnDecayDays: true },
  });

  if (!guildConfig?.warnWeightingEnabled) {
    return countWarns(guildId, targetUserId, targetUserIds);
  }

  const decayCutoff = guildConfig.warnDecayDays
    ? new Date(Date.now() - guildConfig.warnDecayDays * 24 * 60 * 60 * 1000)
    : null;

  const result = await prisma.sanction.aggregate({
    where: {
      guildId,
      ...buildTargetUserWhere(targetUserId, targetUserIds),
      ...(await archiveScoreFilter(guildId)),
      type: SanctionType.WARN,
      ...(decayCutoff ? { createdAt: { gte: decayCutoff } } : {}),
    },
    _sum: { weight: true },
  });

  return result._sum.weight ?? 0;
}

/**
 * Poste l'embed d'un nouveau rapport de sanction dans le salon configuré sur le serveur staff lié.
 * Silencieux si aucun lien/salon n'est configuré.
 */
export async function announceSanctionReportToStaff(
  client: Client,
  report: {
    id: string;
    guildId: string;
    staffPseudo: string;
    memberPseudo: string;
    memberReference: string;
    sanctionType: SanctionType;
    sanctionDurationLabel: string | null;
    detailedReason: string;
    brokenRules: string;
    evidenceLinks: string[];
    incidentAt: Date;
  },
): Promise<void> {
  const { getStaffServerNotifyChannel } = await import('../staff/staffServerService.js');
  const channel = await getStaffServerNotifyChannel(client, report.guildId, 'sanctionReport');
  if (!channel) return;

  const o = { locale: await resolveGuildLocale(report.guildId, client.guilds.cache.get(report.guildId)?.preferredLocale) };
  const mainGuildName = client.guilds.cache.get(report.guildId)?.name ?? report.guildId;
  const evidence = report.evidenceLinks.slice(0, 5).map((link, i) => m.y5_sanctionService_report_evidence_link({ n: i + 1, url: link }, o)).join(' · ');

  const embed = new EmbedBuilder()
    .setTitle(m.y5_sanctionService_report_title({}, o))
    .setColor('#ED4245')
    .addFields(
      { name: m.y5_sanctionService_report_staff({}, o), value: report.staffPseudo, inline: true },
      { name: m.y5_sanctionService_report_member({}, o), value: `${report.memberPseudo} (${report.memberReference})`, inline: true },
      { name: m.y5_sanctionService_field_type({}, o), value: `${report.sanctionType}${report.sanctionDurationLabel ? ` (${report.sanctionDurationLabel})` : ''}`, inline: true },
      { name: m.y5_sanctionService_report_incident({}, o), value: `<t:${Math.floor(report.incidentAt.getTime() / 1000)}:f>`, inline: true },
      { name: m.y5_sanctionService_report_rules({}, o), value: report.brokenRules.slice(0, 1024) || '-', inline: false },
      { name: m.y5_sanctionService_report_detail({}, o), value: report.detailedReason.slice(0, 1024) || '-', inline: false },
      ...(evidence ? [{ name: m.y5_sanctionService_report_evidence({}, o), value: evidence, inline: false }] : []),
    )
    .setFooter({ text: m.y5_sanctionService_report_footer({ server: mainGuildName, id: report.id }, o) })
    .setTimestamp();

  await channel.send({ embeds: [embed], allowedMentions: { parse: [] } }).catch(logFailure('Envoi du rapport', report.id));
}

/**
 * Inscrit au casier une sanction déjà appliquée sur Discord. Un échec ici ne doit pas
 * s'annoncer comme un échec de sanction : le modérateur sanctionnerait une deuxième fois.
 * Renvoie `null` quand l'inscription a échoué, à charge pour l'appelant de le signaler.
 */
export async function recordAppliedSanction<T>(guildId: string, action: string, register: () => Promise<T>): Promise<T | null> {
  try {
    return await register();
  } catch (err) {
    logger.error('Sanction', `${action} appliqué sur ${guildId} mais non inscrit au casier:`, err);
    return null;
  }
}

export async function runGuildBan(guild: Guild, userId: string, reason: string): Promise<void> {
  await guild.members.ban(userId, { reason, deleteMessageSeconds: 0 });
}
