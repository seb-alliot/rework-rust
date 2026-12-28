import { Hono } from 'hono';
import pLimit from 'p-limit';
import { createMiddleware } from 'hono/factory';
import { DiscordAPIError, PermissionFlagsBits, RESTJSONErrorCodes, type Guild, type GuildMember, Client } from 'discord.js';
import prisma from '../../../utils/db.js';
import { notifyMany } from '../../../services/notifications/notifyService.js';
import { logger } from '../../../utils/logger.js';
import { resolveViewTimezone } from '../../../utils/timezone.js';
import * as altAccountService from '../../../services/moderation/altAccountService.js';
import { invalidateLinkedCaches, onAccountsLinked, setPrimaryAccount } from '../../../services/moderation/linkedSanctionService.js';
import { pickPrimary } from '../../../services/moderation/linkedSanctionSettings.js';
import { scanGuildMembersForYoungAccounts, getDetectionEvidence, type DetectionEvidence } from '../../../services/moderation/dcDetectionService.js';
import { recordDecision } from '../../../services/moderation/dc/learning.js';
import { resolveMemberAvatarUrl } from '../../../services/moderation/memberIdentityService.js';

const DETECTION_EVIDENCE_CONCURRENCY = 8;
import { findPresenceOptOuts } from '../../../services/core/presencePrivacyService.js';
import { LinkedAccountType, LinkedAccountStatus } from '@prisma/client';
import { getGuildName, getGuildMembers, buildMemberCaseData, pushAudit, safePushAudit, broadcastDashboardStateChange, formatDurationFr, getDashboardUrl, type MemberCaseQuickAction, type FeatureAccessMap } from '../../shared.js';
import {
  recordAppliedSanction,
  registerBanSanction,
  registerKickSanction,
  registerTimeoutSanction,
  registerWarnSanction,
  runGuildBan,
} from '../../../services/moderation/sanctionService.js';
import { sendBanAppealNotificationDM } from '../../../services/moderation/banAppealService.js';

import { auditUserOf, fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';
import { getCachedFeatureAccess } from './featureGate.js';
import { BULK_ROLE_ERRORS, bulkRoleRefusal, parseBulkRoleRequest, runBulkRole } from '../../../services/core/bulkMemberRoles.js';
import { roleGrantsAdministrator } from '../../../services/moderation/adminLockService.js';
import { cellRoleIds } from '../../../services/staff/wellbeingRoles.js';
declare module 'hono' {
  interface ContextVariableMap {
    memberFeatureAccess: FeatureAccessMap;
  }
}

export function createMembersRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  /**
   * Carte des droits par section. Calculée sur l'accès réel et non élevé :
   * elle est mise en cache pour toutes les fonctionnalités (voir guildGate).
   */
  const loadFeatureAccess = createMiddleware(async (c, next) => {
    c.set('memberFeatureAccess', await getCachedFeatureAccess(client, c.req.param('guildId')!, c.var.access, c.var.dashboardUser.userId));
    await next();
  });
  const gate = [...guildRoute(client), loadFeatureAccess] as const;

  // 1. Comptes liés : réservé au staff.
  const staffOnly = createMiddleware(async (c, next) => {
    const level = c.var.effectiveAccess.level;
    if (level !== 'admin' && level !== 'moderator') return send(c, { error: 'Accès refusé' }, 403);
    await next();
  });
  const staffGate = [...gate, staffOnly] as const;

  // 4. Invitations : lecture avec la section Membres, écriture avec la modération.
  const invitationsAccess = createMiddleware(async (c, next) => {
    const access = c.var.effectiveAccess;
    const featureAccess = c.var.memberFeatureAccess;
    if (c.req.method === 'GET') {
      if (!access.canManageSettings && !featureAccess?.members?.canView) return send(c, { error: 'Accès refusé' }, 403);
    } else {
      const canModerate = access.canModerateContent || access.canManageSettings || featureAccess?.members?.canModerate;
      if (!canModerate) return send(c, { error: 'Action non autorisée. Modération requise.' }, 403);
    }
    await next();
  });
  const invitationsGate = [...gate, invitationsAccess] as const;

  router.patch(`${base}/linked-accounts/:id`, ...staffGate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const auditUser = auditUserOf(c);
    try {
      const id = c.req.param('id');
      const body = await readBody<{ status: 'VALIDATED' | 'REJECTED' }>(c);
      
      if (!body?.status) {
        return send(c, { error: 'Statut requis' }, 400);
      }
      if (body.status !== 'VALIDATED' && body.status !== 'REJECTED') {
        return send(c, { error: 'Statut invalide' }, 400);
      }

      // Filtré par serveur : le lien d'un autre serveur se validait ou se supprimait sinon.
      const link = await prisma.linkedAccount.findFirst({
        where: { id, guildId }
      });

      if (!link) {
        return send(c, { error: 'Lien introuvable' }, 404);
      }

      const updatedLink = await prisma.linkedAccount.update({
        where: { id },
        data: { status: body.status }
      });
      // Liaison validée : sanctions en cours et réglage « un seul compte » s'appliquent au groupe.
      if (body.status === 'VALIDATED') await onAccountsLinked(client, guildId, [link.user1Id, link.user2Id]).catch(() => null);
      else await invalidateLinkedCaches(guildId);

      await pushAudit(guildId, {
        channelId: null,
        user: auditUser,
        action: body.status === 'VALIDATED' ? 'Validation Compte Lié' : 'Rejet Compte Lié',
        context: `Comptes: ${link.user1Id} et ${link.user2Id}`,
        module: 'Membres',
        eventType: 'Settings',
        details: `Statut: ${body.status} | Compte 1: ${link.user1Id} | Compte 2: ${link.user2Id}`,
      });

      if (body.status === 'VALIDATED') {
        const discordGuild = client.guilds.cache.get(guildId);
        await notifyMany([link.user1Id, link.user2Id], {
          guildId,
          kind: 'security.alt_linked',
          title: 'Comptes liés officiellement',
          message: `Vos comptes **<@${link.user1Id}>** et **<@${link.user2Id}>** ont été reliés sur **${discordGuild?.name || 'le serveur'}**.`,
          severity: 'SUCCESS',
          actorId: user.userId,
        });
      }

      return send(c, updatedLink);
    } catch (err) {
      logger.error('LinkedAccountsAPI', 'Error updating linked account:', err);
      return fail(c, err, 'Erreur lors de la mise à jour du compte lié', 'LinkedAccountsAPI');
    }
  });

  router.delete(`${base}/linked-accounts/:id`, ...staffGate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const auditUser = auditUserOf(c);
    try {
      const id = c.req.param('id');
      // Filtré par serveur : le lien d'un autre serveur se validait ou se supprimait sinon.
      const link = await prisma.linkedAccount.findFirst({
        where: { id, guildId }
      });

      if (!link) {
        return send(c, { error: 'Lien introuvable' }, 404);
      }

      await prisma.linkedAccount.delete({
        where: { id }
      });
      await invalidateLinkedCaches(guildId);

      await pushAudit(guildId, {
        channelId: null,
        user: auditUser,
        action: 'Suppression Compte Lié',
        context: `Comptes: ${link.user1Id} et ${link.user2Id}`,
        module: 'Membres',
        eventType: 'Settings',
        details: `Compte 1: ${link.user1Id} | Compte 2: ${link.user2Id}`,
      });

      const discordGuild = client.guilds.cache.get(guildId);
      await notifyMany([link.user1Id, link.user2Id], {
        guildId,
        kind: 'security.alt_unlinked',
        title: 'Comptes déliés',
        message: `Vos comptes **<@${link.user1Id}>** et **<@${link.user2Id}>** ont été séparés sur **${discordGuild?.name || 'le serveur'}**.`,
        severity: 'WARNING',
        actorId: user.userId,
      });

      return send(c, { success: true });
    } catch (err) {
      logger.error('LinkedAccountsAPI', 'Error deleting linked account:', err);
      return fail(c, err, 'Erreur lors de la suppression du compte lié', 'LinkedAccountsAPI');
    }
  });

  // Groupes de comptes liés (liaisons validées) et choix du compte principal.
  router.get(`${base}/linked-groups`, ...staffGate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const links = await prisma.linkedAccount.findMany({
        where: { guildId, status: 'VALIDATED' },
        select: { user1Id: true, user2Id: true },
        take: 5000,
      });
      const parent = new Map<string, string>();
      const find = (x: string): string => {
        let root = parent.get(x) ?? x;
        while ((parent.get(root) ?? root) !== root) root = parent.get(root)!;
        parent.set(x, root);
        return root;
      };
      for (const l of links) parent.set(find(l.user1Id), find(l.user2Id));
      const members = new Map<string, string[]>();
      for (const id of new Set(links.flatMap((l) => [l.user1Id, l.user2Id]))) {
        const root = find(id);
        members.set(root, [...(members.get(root) ?? []), id]);
      }
      const allIds = [...members.values()].flat();
      const [chosen, profiles] = await Promise.all([
        prisma.linkedAccountPrimary.findMany({ where: { guildId, userId: { in: allIds } }, select: { userId: true } }),
        prisma.memberProfile.findMany({ where: { guildId, userId: { in: allIds } }, select: { userId: true, username: true, avatarUrl: true } }),
      ]);
      const profileMap = new Map(profiles.map((p) => [p.userId, p]));
      const chosenIds = chosen.map((p) => p.userId);
      const groups = [...members.values()].map((ids) => {
        const primaryId = pickPrimary(ids, chosenIds);
        return {
          primaryId,
          accounts: ids.map((id) => ({ userId: id, username: profileMap.get(id)?.username ?? null, avatarUrl: profileMap.get(id)?.avatarUrl ?? null })),
        };
      });
      return send(c, { groups });
    } catch (err) {
      logger.error('LinkedAccountsAPI', 'Error fetching linked groups:', err);
      return fail(c, err, 'Erreur lors de la récupération des groupes de comptes liés', 'LinkedAccountsAPI');
    }
  });

  router.put(`${base}/linked-groups/primary`, ...staffGate, async (c) => {
    const guildId = c.req.param('guildId');
    const auditUser = auditUserOf(c);
    try {
      const body = await readBody<{ userId?: string }>(c);
      const userId = typeof body?.userId === 'string' && /^\d{15,25}$/.test(body.userId) ? body.userId : null;
      if (!userId) return send(c, { error: 'Compte requis' }, 400);
      const done = await setPrimaryAccount(guildId, userId, c.var.dashboardUser.userId);
      if (!done) return send(c, { error: 'Ce compte n\'a aucun compte lié.' }, 404);
      await onAccountsLinked(client, guildId, [userId]);
      await pushAudit(guildId, {
        channelId: null,
        user: auditUser,
        action: 'Compte principal',
        context: `Compte: ${userId}`,
        module: 'Membres',
        eventType: 'Settings',
        details: `Compte principal du groupe : ${userId}`,
      });
      return send(c, { ok: true });
    } catch (err) {
      logger.error('LinkedAccountsAPI', 'Error setting primary account:', err);
      return fail(c, err, 'Erreur lors du choix du compte principal', 'LinkedAccountsAPI');
    }
  });

  router.get(`${base}/detections`, ...gate, async (c) => {
    const featureAccess = c.var.memberFeatureAccess;
    const guildId = c.req.param('guildId');
    const access = c.var.effectiveAccess;
    try {
      if (!access.canManageSettings && !featureAccess.double_accounts?.canView) {
        return send(c, { error: "Accès refusé. Le module Détections n'est pas accessible." }, 403);
      }

      const discordGuild = client.guilds.cache.get(guildId);
      const discordMembers = new Map<string, GuildMember>();

      if (discordGuild) {
        const allServerMembers = await getGuildMembers(discordGuild).catch(() => null);
        if (allServerMembers) {
          for (const member of allServerMembers.values()) {
            discordMembers.set(member.id, member);
          }
        }
      }

      const suspiciousMembersRaw = await prisma.memberProfile.findMany({
        where: { guildId, isSuspectedDC: true },
        orderBy: [{ lastSeenAt: 'desc' }, { guildJoinedAt: 'desc' }],
        take: 200,
        select: {
          userId: true, username: true, displayName: true, userTag: true,
          avatarUrl: true, isBot: true, accountCreatedAt: true, guildJoinedAt: true,
          guildLeftAt: true, lastSeenAt: true, messageCount: true, isSuspectedDC: true,
        },
      });

      // Garde-fou : évite les userId en double (ex. lignes member_profiles dupliquées en base)
      // qui feraient planter le keyed #each côté dashboard (each_key_duplicate).
      const seenUserIds = new Set<string>();
      const suspiciousMembers = suspiciousMembersRaw.filter((member) => {
        if (seenUserIds.has(member.userId)) return false;
        seenUserIds.add(member.userId);
        return true;
      });

      // Confidentialité : un membre ayant coupé le suivi de sa présence
      // n'expose pas son statut en ligne, même dans une vue de modération.
      const presenceOptOuts = await findPresenceOptOuts(guildId, suspiciousMembers.map((member) => member.userId));

      // Les alts étaient résolus un par un, au fil de l'itération : jusqu'à
      // cinq `findUnique` séquentiels par membre suspect, soit plusieurs
      // centaines d'allers-retours pour une seule ouverture de la page. On
      // collecte donc d'abord toutes les preuves, puis on charge les profils
      // cités en une seule requête.
      //
      // Preuves légères seulement : l'analyse profonde de chaque suspect faisait
      // dépasser le délai du dashboard, qui affichait alors une liste vide.
      // Elle se lit suspect par suspect, sur GET /detections/:userId.
      const limit = pLimit(DETECTION_EVIDENCE_CONCURRENCY);
      const evidences = await Promise.all(
        suspiciousMembers.map((member) => limit(() => getDetectionEvidence(guildId, member.userId, { deep: false }).catch(() => null))),
      );

      const altIds = new Set<string>();
      for (const evidence of evidences) {
        for (const altId of evidence?.suspectedAlts?.slice(0, 5) ?? []) altIds.add(altId);
      }

      const altProfiles = altIds.size > 0
        ? await prisma.memberProfile.findMany({
            where: { guildId, userId: { in: [...altIds] } },
            select: { userId: true, username: true, avatarUrl: true },
          }).catch(() => [])
        : [];
      const altProfileByUserId = new Map(altProfiles.map((profile) => [profile.userId, profile]));

      const detections = suspiciousMembers.map((member, index) => {
        const discordMember = discordMembers.get(member.userId) ?? null;
        const accountCreatedAt = member.accountCreatedAt?.toISOString() ?? null;
        const guildJoinedAt = discordMember?.joinedAt?.toISOString() ?? member.guildJoinedAt?.toISOString() ?? null;
        const createdTs = member.accountCreatedAt?.getTime() ?? null;
        const joinedTs = discordMember?.joinedTimestamp ?? member.guildJoinedAt?.getTime() ?? null;
        const accountAgeMs = createdTs !== null && joinedTs !== null ? Math.max(0, joinedTs - createdTs) : null;

        const evidence = evidences[index];

        return {
          id: member.userId,
          username: member.username ?? null,
          displayName: member.displayName ?? member.userTag ?? member.username ?? null,
          avatarUrl: resolveMemberAvatarUrl(discordMember, 256) ?? member.avatarUrl ?? null,
          isBot: member.isBot,
          accountCreatedAt, guildJoinedAt,
          guildLeftAt: member.guildLeftAt?.toISOString() ?? null,
          lastSeenAt: member.lastSeenAt?.toISOString() ?? null,
          messageCount: member.messageCount ?? 0,
          isOnServer: !!discordMember,
          presenceStatus: discordMember
            ? (presenceOptOuts.has(member.userId) ? null : discordMember.presence?.status ?? null)
            : 'left',
          accountAgeMs,
          accountAgeLabel: accountAgeMs !== null ? formatDurationFr(accountAgeMs) : 'Inconnue',
          ...detectionEvidencePayload(evidence, altProfileByUserId, discordMembers),
        };
      });

      return send(c, { total: detections.length, detections });
    } catch (err) {
      logger.error('MembersAPI', 'Error fetching suspected detections:', err);
      return fail(c, err, 'Erreur lors du chargement des détections', 'MembersAPI');
    }
  });

  router.get(`${base}/detections/:userId`, ...gate, async (c) => {
    const featureAccess = c.var.memberFeatureAccess;
    const guildId = c.req.param('guildId');
    const access = c.var.effectiveAccess;
    const userId = c.req.param('userId');
    try {
      if (!access.canManageSettings && !featureAccess.double_accounts?.canView) {
        return send(c, { error: "Accès refusé. Le module Détections n'est pas accessible." }, 403);
      }

      const evidence = await getDetectionEvidence(guildId, userId);
      if (!evidence) return send(c, { error: 'Aucune détection pour ce membre.' }, 404);

      const altIds = evidence.suspectedAlts.slice(0, 5);
      const altProfiles = altIds.length > 0
        ? await prisma.memberProfile.findMany({
            where: { guildId, userId: { in: altIds } },
            select: { userId: true, username: true, avatarUrl: true },
          }).catch(() => [])
        : [];
      const discordGuild = client.guilds.cache.get(guildId);
      const discordMembers = new Map<string, GuildMember>();
      for (const altId of altIds) {
        const member = discordGuild?.members.cache.get(altId);
        if (member) discordMembers.set(altId, member);
      }

      return send(c, detectionEvidencePayload(
        evidence,
        new Map(altProfiles.map((profile) => [profile.userId, profile])),
        discordMembers,
      ));
    } catch (err) {
      logger.error('MembersAPI', 'Error fetching detection evidence:', err);
      return fail(c, err, "Erreur lors de l'analyse du membre", 'MembersAPI');
    }
  });

  router.post(`${base}/detections/:userId/link`, ...gate, async (c) => {
    const featureAccess = c.var.memberFeatureAccess;
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const access = c.var.effectiveAccess;
    const userId = c.req.param('userId');
    try {
      if (!access.canManageSettings && !featureAccess.double_accounts?.canModerate) {
        return send(c, { error: 'Accès refusé.' }, 403);
      }
      const targetUserId = userId;
      const body = await readBody<{ altUserId: string; reason?: string }>(c);
      if (!body?.altUserId) {
        return send(c, { error: 'altUserId requis.' }, 400);
      }
      await altAccountService.linkAccounts({
        guildId, user1Id: targetUserId, user2Id: body.altUserId,
        type: LinkedAccountType.AUTOMATIC, status: LinkedAccountStatus.VALIDATED,
        reason: body.reason || 'Lié depuis le dashboard (détection).',
        linkedByUserId: user.userId,
      });
      await prisma.memberProfile.updateMany({
        where: { guildId, userId: { in: [targetUserId, body.altUserId] } },
        data: { isSuspectedDC: false },
      }).catch(() => null);
      return send(c, { success: true });
    } catch (err) {
      logger.error('MembersAPI', 'Error linking from detection:', err);
      return fail(c, err, 'Erreur lors de la liaison.', 'MembersAPI');
    }
  });

  router.post(`${base}/detections/:userId/dismiss`, ...gate, async (c) => {
    const featureAccess = c.var.memberFeatureAccess;
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const access = c.var.effectiveAccess;
    const userId = c.req.param('userId');
    try {
      if (!access.canManageSettings && !featureAccess.double_accounts?.canModerate) {
        return send(c, { error: 'Accès refusé.' }, 403);
      }
      const targetUserId = userId;
      await prisma.memberProfile.updateMany({
        where: { guildId, userId: targetUserId },
        data: { isSuspectedDC: false },
      });
      // Même apprentissage que le bouton « Faux positif » de l'alerte Discord.
      void recordDecision(guildId, [targetUserId], 'FALSE_POSITIVE', user.userId);
      return send(c, { success: true });
    } catch (err) {
      logger.error('MembersAPI', 'Error dismissing detection:', err);
      return fail(c, err, 'Erreur.', 'MembersAPI');
    }
  });

  router.post(`${base}/detections/scan`, ...gate, async (c) => {
    const featureAccess = c.var.memberFeatureAccess;
    const guildId = c.req.param('guildId');
    const access = c.var.effectiveAccess;
    try {
      if (!access.canManageSettings && !featureAccess.double_accounts?.canModerate) {
        return send(c, { error: "Accès refusé. Vous n'avez pas les permissions nécessaires pour lancer un scan." }, 403);
      }

      const discordGuild = client.guilds.cache.get(guildId);
      if (!discordGuild) {
        return send(c, { error: 'Serveur Discord introuvable ou inaccessible par le bot' }, 404);
      }

      let thresholdMs: number | undefined = undefined;
      const body = await readBody<{ thresholdDays?: number }>(c).catch(() => null);
      if (body && body.thresholdDays !== undefined) {
        const days = Number(body.thresholdDays);
        if (Number.isNaN(days) || days < 1 || days > 30 || !Number.isInteger(days)) {
          return send(c, { error: 'Le seuil de jours doit être un entier compris entre 1 et 30.' }, 400);
        }
        thresholdMs = days * 24 * 60 * 60 * 1000;
      }

      const result = await scanGuildMembersForYoungAccounts(discordGuild, thresholdMs);

      return send(c, {
        success: true,
        scannedCount: result.scannedCount,
        flaggedCount: result.flaggedCount,
      });
    } catch (err) {
      logger.error('MembersAPI', 'Error scanning suspected detections:', err);
      return fail(c, err, 'Erreur lors du scan des détections', 'MembersAPI');
    }
  });

  router.get(`${base}/members/:userId`, ...gate, async (c) => {
    const canViewMembers = c.var.effectiveAccess.canManageSettings || c.var.memberFeatureAccess?.members?.canView !== false;
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const userId = c.req.param('userId');
    if (!canViewMembers) {
      return send(c, { error: 'Accès refusé. La section Membres ne vous est pas ouverte.', code: 'feature_denied', featureKey: 'members' }, 403);
    }
    try {
      const canReadMessages = ['admin', 'moderator'].includes(c.var.effectiveAccess.level);
      const memberCase = await buildMemberCaseData(client, guildId, userId, user, canReadMessages, {
        bannerLater: c.req.query('banner') === 'later',
      });
      if (!memberCase) {
        return send(c, { error: 'Membre introuvable ou identifiant invalide.' }, 404);
      }
      return send(c, memberCase);
    } catch (err) {
      logger.error('MembersAPI', `Error building member case for ${userId}:`, err);
      return fail(c, err, 'Erreur lors de la construction du dossier membre', 'MembersAPI');
    }
  });

  // La bannière d'un compte, que seul un appel à Discord donne : demandée à part
  // par la fiche, qui s'affiche sans l'attendre (`?banner=later`).
  router.get(`${base}/members/:userId/banner`, ...gate, async (c) => {
    const canViewMembers = c.var.effectiveAccess.canManageSettings || c.var.memberFeatureAccess?.members?.canView !== false;
    const guildId = c.req.param('guildId');
    const userId = c.req.param('userId');
    if (!canViewMembers) {
      return send(c, { error: 'Accès refusé. La section Membres ne vous est pas ouverte.', code: 'feature_denied', featureKey: 'members' }, 403);
    }
    const discordGuild = client.guilds.cache.get(guildId);
    if (!discordGuild || !/^\d{17,20}$/.test(userId)) {
      return send(c, { error: 'Membre introuvable ou identifiant invalide.' }, 404);
    }
    try {
      const giveUp = () => new Promise<null>((resolve) => setTimeout(() => resolve(null), 5000));
      const [account, member, profile] = await Promise.all([
        Promise.race([client.users.fetch(userId, { force: true }).catch(() => null), giveUp()]),
        Promise.race([discordGuild.members.fetch(userId).catch(() => null), giveUp()]),
        prisma.memberProfile.findUnique({
          where: { guildId_userId: { guildId, userId } },
          select: { bannerUrl: true },
        }).catch(() => null),
      ]);
      // Même ordre que le dossier : bannière du serveur, du compte, puis celle gardée en base.
      const bannerUrl = member?.displayBannerURL({ size: 1024 }) ?? account?.bannerURL({ size: 1024 }) ?? profile?.bannerUrl ?? null;
      return send(c, { bannerUrl });
    } catch (err) {
      logger.error('MembersAPI', `Error reading the banner of ${userId}:`, err);
      return fail(c, err, 'Erreur lors de la lecture de la bannière', 'MembersAPI');
    }
  });

  /** Ajout ou retrait d'un rôle aux membres cochés dans la liste. */
  router.post(`${base}/members/bulk-roles`, ...gate, async (c) => {
    const canModerateMembers = c.var.effectiveAccess.canManageSettings
      || (c.var.effectiveAccess.canModerateContent && c.var.memberFeatureAccess?.members?.canModerate !== false)
      || c.var.memberFeatureAccess?.members?.canModerate === true;
    if (!canModerateMembers) {
      return send(c, { error: 'Action de modération non autorisée.' }, 403);
    }
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const request = parseBulkRoleRequest(await readBody(c));
    if ('error' in request) {
      return send(c, { error: BULK_ROLE_ERRORS[request.error], code: request.error }, 400);
    }
    const discordGuild = client.guilds.cache.get(guildId);
    if (!discordGuild) {
      return send(c, { error: 'Serveur Discord introuvable.' }, 404);
    }
    const role = discordGuild.roles.cache.get(request.roleId);
    if (!role) {
      return send(c, { error: 'Rôle introuvable' }, 404);
    }

    try {
      const actorMember = await discordGuild.members.fetch(user.userId).catch(() => null);
      const refusal = bulkRoleRefusal(request.action, {
        id: role.id,
        isEveryone: role.id === guildId,
        managed: role.managed,
        grantsAdministrator: roleGrantsAdministrator(role.permissions.bitfield),
        position: role.position,
      }, {
        isOwner: discordGuild.ownerId === user.userId,
        canManageRoles: actorMember?.permissions.has(PermissionFlagsBits.ManageRoles) ?? false,
        highestPosition: actorMember?.roles.highest.position ?? -1,
        botHighestPosition: discordGuild.members.me?.roles.highest.position ?? -1,
        cellRoleIds: await cellRoleIds(guildId),
      });
      if (refusal) {
        return send(c, { error: BULK_ROLE_ERRORS[refusal], code: refusal }, 403);
      }

      const verb = request.action === 'add' ? 'Ajout' : 'Retrait';
      const reason = `${verb} groupé depuis le dashboard par ${user.username ?? user.userId}`;
      const result = await runBulkRole(request.action, request.userIds, {
        fetch: (id) => discordGuild.members.fetch(id).catch(() => null),
        hasRole: (member) => member.roles.cache.has(role.id),
        apply: async (member) => {
          if (request.action === 'add') await member.roles.add(role, reason);
          else await member.roles.remove(role, reason);
        },
      });

      await safePushAudit(guildId, {
        user: auditUserOf(c),
        action: `${verb} groupé d'un rôle`,
        context: getGuildName(client, guildId),
        module: 'Membres',
        eventType: 'Manuel',
        details: `Rôle ${role.name} (${role.id}) : ${result.done} modifié(s), ${result.skipped} inchangé(s), ${result.failed} en échec, sur ${request.userIds.length} membre(s) sélectionné(s).`,
        channelId: null,
      }, 'MembersAPI');

      return send(c, { ok: true, ...result });
    } catch (err) {
      logger.error('MembersAPI', 'Error applying bulk role change:', err);
      return fail(c, err, 'Erreur lors de la modification des rôles', 'MembersAPI');
    }
  });

  router.post(`${base}/members/:userId/actions`, ...gate, async (c) => {
    const canModerateMembers = c.var.effectiveAccess.canManageSettings
      || (c.var.effectiveAccess.canModerateContent && c.var.memberFeatureAccess?.members?.canModerate !== false)
      || c.var.memberFeatureAccess?.members?.canModerate === true;
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const auditUser = auditUserOf(c);
    if (!canModerateMembers) {
      return send(c, { error: 'Action de modération non autorisée.' }, 403);
    }

    const rawUserId = c.req.param('userId')!;
    const userId = rawUserId.startsWith('!') ? rawUserId.substring(1) : rawUserId;
    const body = await readBody<{
      type?: MemberCaseQuickAction;
      reason?: string;
      durationMs?: number | null;
    }>(c);

    const action = body?.type;
    const reason = body?.reason?.trim() || 'Action lancée depuis le profil membre.';
    const discordGuild = client.guilds.cache.get(guildId);
    if (!discordGuild) {
      return send(c, { error: 'Serveur Discord introuvable.' }, 404);
    }

    try {
      const targetUser = await client.users.fetch(userId).catch(() => null);
      const targetMember = await discordGuild.members.fetch(userId).catch(() => null);
      const moderator = { id: user.userId, tag: user.username ?? `Utilisateur ${user.userId}` };
      const target = {
        id: userId,
        tag: targetUser?.tag ?? targetMember?.user.tag ?? `Utilisateur ${userId}`,
      };

      if (!action || !['WARN', 'KICK', 'TIMEOUT', 'BAN', 'REQUEST_VERIFICATION'].includes(action)) {
        return send(c, { error: "Type d'action invalide." }, 400);
      }

      // Mêmes garde-fous que `/sanction` : ni soi-même, ni le bot, ni un membre placé au moins aussi
      // haut. Un membre du dashboard absent du serveur (admin global) n'a pas de rôle à comparer.
      if (userId === user.userId) {
        return send(c, { error: 'Tu ne peux pas te sanctionner toi-même.' }, 403);
      }
      if (userId === client.user?.id) {
        return send(c, { error: 'Tu ne peux pas sanctionner le bot.' }, 403);
      }
      if (targetMember && discordGuild.ownerId !== user.userId) {
        const actorMember = await discordGuild.members.fetch(user.userId).catch(() => null);
        if (
          userId === discordGuild.ownerId ||
          (actorMember && targetMember.roles.highest.position >= actorMember.roles.highest.position)
        ) {
          return send(c, { error: 'Tu ne peux pas sanctionner un membre placé au-dessus de toi ou au même rang.' }, 403);
        }
      }

      if (action === 'REQUEST_VERIFICATION') {
        if (!targetMember) {
          return send(c, { error: 'Le membre doit être présent sur le serveur.' }, 404);
        }
        if (!targetMember.moderatable) {
          return send(c, { error: 'Le bot ne peut pas appliquer de timeout à ce membre.' }, 400);
        }

        const {
          createVerificationSession,
          buildVerificationUrl,
          buildVerificationEmbed,
        } = await import('../../../services/moderation/securityVerificationService.js');

        const { isVerificationRequestSpam, checkVerificationEligibility, VERIFICATION_SPAM_MESSAGE } = await import('../../../services/moderation/verificationSpamGuard.js');
        if (await isVerificationRequestSpam(client, {
          guildId,
          guildName: discordGuild.name,
          moderatorId: moderator.id,
          moderatorTag: moderator.tag,
        })) {
          return send(c, { error: VERIFICATION_SPAM_MESSAGE }, 429);
        }

        // Anti-spam : chaque demande timeout le membre 28 jours et lui envoie un
        // MP. Une par semaine et par membre, 5 par heure sur tout le bot (issue #216).
        const eligibility = await checkVerificationEligibility(client, {
          guildId,
          guildName: discordGuild.name,
          userId,
          moderatorTag: moderator.tag,
        });
        if (!eligibility.allowed) {
          return send(c, {
            error: eligibility.message,
            verifications: {
              hasPending: eligibility.reason === 'PENDING',
              cooldownUntil: eligibility.cooldownUntil?.toISOString() ?? null,
            },
          }, eligibility.reason === 'PENDING' ? 409 : 429);
        }

        const token = await createVerificationSession(guildId, userId);

        // 28 days timeout to force verification
        const TIMEOUT_DURATION = 28 * 24 * 60 * 60 * 1000;
        await targetMember.timeout(TIMEOUT_DURATION, `Vérification de sécurité requise par ${moderator.tag}`).catch((err) => {
          logger.error('MembersAPI', `Failed to timeout ${userId}:`, err);
        });

        const verifyUrl = buildVerificationUrl(getDashboardUrl(), guildId, token);
        const guildConfig = await prisma.guild.findUnique({
          where: { id: guildId },
          select: {
            verificationEmbedTitle: true,
            verificationEmbedDesc: true,
            verificationEmbedColor: true,
          },
        });
        const embedTitle = guildConfig?.verificationEmbedTitle || "Vérification de sécurité";
        const embedDesc = guildConfig?.verificationEmbedDesc || "Vous devez vérifier votre identité pour regagner l'accès au serveur.";
        const embedColor = guildConfig?.verificationEmbedColor || "#5865F2";
        
        const { embed, row } = buildVerificationEmbed(
          discordGuild.name,
          embedTitle,
          embedDesc,
          embedColor,
          verifyUrl
        );

        let dmSent = false;
        try {
          await targetMember.send({ embeds: [embed], components: [row] });
          dmSent = true;
        } catch (err) {
          logger.warn('MembersAPI', `Failed to send DM to ${targetMember.user.tag}:`, err);
        }

        await pushAudit(guildId, {
          user: auditUser,
          action: 'Demande de vérification forcée',
          context: getGuildName(client, guildId),
          module: 'Sanctions',
          eventType: 'Manuel',
          details: `Vérification forcée pour ${target.tag} (${target.id}). Raison: ${reason}. DM envoyé: ${dmSent ? 'Oui' : 'Non'}. Membre mis en Timeout.`,
          channelId: null,
        });

        return send(c, { ok: true, dmSent });
      }

      if (action === 'WARN') {
        const sanction = await registerWarnSanction({ guildId, target, moderator, reason });

        await pushAudit(guildId, {
          user: auditUser,
          action: 'Warn depuis le profil membre',
          context: getGuildName(client, guildId),
          module: 'Sanctions',
          eventType: 'Manuel',
          details: `Warn appliqué à ${target.tag} (${target.id}). Raison: ${reason}`,
          channelId: null,
        });

        broadcastDashboardStateChange(guildId, 'member_warned');
        return send(c, { ok: true, sanctionId: sanction.id });
      }

      if (action === 'KICK') {
        if (!targetMember) {
          return send(c, { error: 'Le membre doit être présent sur le serveur pour être expulsé.' }, 404);
        }
        if (!targetMember.kickable) {
          return send(c, { error: 'Le bot ne peut pas exclure ce membre.' }, 400);
        }

        await targetMember.kick(`${reason} | Modération: ${user.username ?? user.userId}`);
        // Passé ce point le membre est expulsé : rien de ce qui suit ne doit répondre en
        // échec, sinon le modérateur relance l'action.
        const sanction = await recordAppliedSanction(guildId, 'Kick', () => registerKickSanction({ guildId, target, moderator, reason }));

        await pushAudit(guildId, {
          user: auditUser,
          action: 'Kick depuis le profil membre',
          context: getGuildName(client, guildId),
          module: 'Sanctions',
          eventType: 'Manuel',
          details: `Kick appliqué à ${target.tag} (${target.id}). Raison: ${reason}`,
          channelId: null,
        }).catch((err) => logger.error('MembersAPI', `Audit du kick de ${userId} en échec:`, err));

        broadcastDashboardStateChange(guildId, 'member_kicked');
        return send(c, sanction ? { ok: true, sanctionId: sanction.id } : { ok: true, sanctionId: null, recordFailed: true });
      }

      if (action === 'TIMEOUT') {
        if (!targetMember) {
          return send(c, { error: 'Le membre doit être présent sur le serveur pour un timeout.' }, 404);
        }
        if (!targetMember.moderatable) {
          return send(c, { error: 'Le bot ne peut pas appliquer de timeout à ce membre.' }, 400);
        }

        const durationMs = Number(body?.durationMs ?? 0);
        if (!Number.isFinite(durationMs) || durationMs <= 0) {
          return send(c, { error: 'Une durée valide en millisecondes est requise pour le timeout.' }, 400);
        }

        const sanction = await registerTimeoutSanction({
          guildId,
          target,
          moderator,
          reason,
          durationMs,
          member: targetMember,
        });

        await pushAudit(guildId, {
          user: auditUser,
          action: 'Timeout depuis le profil membre',
          context: getGuildName(client, guildId),
          module: 'Sanctions',
          eventType: 'Manuel',
          details: `Timeout appliqué à ${target.tag} (${target.id}) pour ${Math.floor(durationMs / 1000)}s. Raison: ${reason}`,
          channelId: null,
        });

        broadcastDashboardStateChange(guildId, 'member_timeout');
        return send(c, { ok: true, sanctionId: sanction.id });
      }

      if (action === 'BAN') {
        if (targetMember && !targetMember.bannable) {
          return send(c, { error: 'Le bot ne peut pas bannir ce membre.' }, 400);
        }

        // Le DM avec le lien d'appel doit partir avant le ban (sinon le bot
        // peut ne plus partager de serveur avec le membre pour lui écrire).
        await sendBanAppealNotificationDM(client, guildId, userId).catch(() => false);
        await runGuildBan(discordGuild, userId, `${reason} | Modération: ${user.username ?? user.userId}`);
        const sanction = await recordAppliedSanction(guildId, 'Ban', () => registerBanSanction({ guildId, target, moderator, reason }));

        await pushAudit(guildId, {
          user: auditUser,
          action: 'Ban depuis le profil membre',
          context: getGuildName(client, guildId),
          module: 'Sanctions',
          eventType: 'Manuel',
          details: `Ban appliqué à ${target.tag} (${target.id}). Raison: ${reason}`,
          channelId: null,
        }).catch((err) => logger.error('MembersAPI', `Audit du ban de ${userId} en échec:`, err));

        broadcastDashboardStateChange(guildId, 'member_banned');
        return send(c, sanction ? { ok: true, sanctionId: sanction.id } : { ok: true, sanctionId: null, recordFailed: true });
      }
    } catch (err) {
      logger.error('MembersAPI', `Error executing moderation action for ${userId}:`, err);
      return fail(c, err, "Erreur lors de l'exécution de l'action de modération", 'MembersAPI');
    }
  });

  router.post(`${base}/invitations/suspended-inviters`, ...invitationsGate, async (c) => {
    const method = c.req.method;
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const auditUser = auditUserOf(c);
    if (method === 'POST') {
      try {
        const body = await readBody<{
          userId: string;
          userTag?: string;
          reason?: string;
          cascade?: boolean;
        }>(c);

        if (!body?.userId || !isValidSnowflake(body.userId)) {
          return send(c, { error: 'ID utilisateur Discord invalide' }, 400);
        }

        const userId = body.userId;
        const userTag = body.userTag || null;
        const reason = body.reason || null;
        const cascade = !!body.cascade;

        const [suspendedInviter] = await prisma.$transaction([
          prisma.suspendedInviter.upsert({
            where: { guildId_userId: { guildId, userId } },
            update: { userTag, reason },
            create: { guildId, userId, userTag, reason },
          }),
          ...(cascade
            ? [prisma.guildInvite.updateMany({ where: { guildId, inviterId: userId }, data: { isSuspended: true } })]
            : []),
        ]);

        let cascadeResult = null;

        if (cascade) {
          const discordGuild = client.guilds.cache.get(guildId) || await client.guilds.fetch(guildId).catch(() => null);
          if (discordGuild) {
            const activeJoins = await prisma.memberInvite.findMany({
              where: {
                guildId,
                inviterId: userId,
                leftAt: null,
              },
            });

            const actorMember = discordGuild.ownerId === user.userId
              ? null
              : await discordGuild.members.fetch(user.userId).catch(() => null);
            cascadeResult = await kickJoinedMembers(
              discordGuild,
              activeJoins,
              `Purge cascade créateur suspendu ${userId} par ${auditUser}`,
              // Même règle que les sanctions : on n'expulse pas un membre placé au moins aussi haut.
              (member) => (actorMember && member.roles.highest.position >= actorMember.roles.highest.position)
                || member.id === user.userId || member.id === discordGuild.ownerId,
            );
          }
        }

        await pushAudit(guildId, {
          user: auditUser,
          action: "Suspension créateur d'invitations",
          context: getGuildName(client, guildId),
          module: 'Invitations',
          eventType: 'Manuel',
          details: `Créateur suspendu : ${userId} (${userTag || 'sans tag'}). Cascade : ${cascade ? 'Oui' : 'Non'}.`,
          channelId: null,
        });

        return send(c, { ok: true, suspendedInviter, cascade: cascadeResult }, 201);
      } catch (err) {
        logger.error('InvitationsAPI', 'Error suspending inviter:', err);
        return fail(c, err, 'Erreur lors de la suspension du créateur', 'InvitationsAPI');
      }
    }
    return send(c, { error: 'Route introuvable' }, 404);
  });

  router.post(`${base}/invitations/inviters/:userId/purge`, ...invitationsGate, async (c) => {
    const method = c.req.method;
    const guildId = c.req.param('guildId');
    const auditUser = auditUserOf(c);
    if (method === 'POST') {
      const userId = c.req.param('userId');
      if (!isValidSnowflake(userId)) {
        return send(c, { error: 'ID utilisateur Discord invalide' }, 400);
      }

      try {
        const discordGuild = client.guilds.cache.get(guildId) || await client.guilds.fetch(guildId).catch(() => null);
        if (!discordGuild) {
          return send(c, { error: 'Serveur Discord introuvable' }, 404);
        }

        const activeJoins = await prisma.memberInvite.findMany({
          where: {
            guildId,
            inviterId: userId,
            leftAt: null,
          },
        });

        const { purgedCount, failedCount } = await kickJoinedMembers(
          discordGuild,
          activeJoins,
          `Purge en cascade par créateur ${userId} par ${auditUser}`,
        );

        await pushAudit(guildId, {
          user: auditUser,
          action: 'Purge en cascade par créateur',
          context: getGuildName(client, guildId),
          module: 'Invitations',
          eventType: 'Manuel',
          details: `Membres invités par ${userId} purgés : ${purgedCount} membre(s) exclu(s)${failedCount > 0 ? `, ${failedCount} échec(s)` : ''}.`,
          channelId: null,
        });

        return send(c, { ok: true, purgedCount, failedCount });
      } catch (err) {
        logger.error('InvitationsAPI', `Error purging inviter members for ${userId}:`, err);
        return fail(c, err, 'Erreur lors de la purge en cascade des membres', 'InvitationsAPI');
      }
    }
    return send(c, { error: 'Route introuvable' }, 404);
  });

  // PUT /api/dashboard/guilds/:guildId/invitations/:code/source
  // PUT /api/dashboard/guilds/:guildId/invitations/:code/suspend
  // DELETE /api/dashboard/guilds/:guildId/invitations/:code
  // POST /api/dashboard/guilds/:guildId/invitations/:code/purge
  router.on(['GET', 'PUT', 'POST', 'DELETE'], [`${base}/invitations/:code`, `${base}/invitations/:code/:sub{source|suspend|purge}`], ...invitationsGate, async (c) => {
    const method = c.req.method;
    const sub = c.req.param('sub');
    const guildId = c.req.param('guildId')!;
    const auditUser = auditUserOf(c);
    const code = c.req.param('code');
    if (!isValidInviteCode(code)) {
      return send(c, { error: "Code d'invitation invalide" }, 400);
    }

    // GET /api/dashboard/guilds/:guildId/invitations/:code
    if (method === 'GET' && !sub) {
      try {
        const invite = await prisma.guildInvite.findUnique({
          where: { code },
        });
        if (!invite || invite.guildId !== guildId) {
          return send(c, { error: 'Invitation introuvable' }, 404);
        }

        // Bornée : la valeur pilote une boucle par jour plus bas.
        const days = Math.min(365, Math.max(1, Math.floor(Number((c.req.query('days') ?? null)) || 30)));

        const now = new Date();
        const startDate = new Date();
        startDate.setDate(now.getDate() - days + 1);
        startDate.setHours(0, 0, 0, 0);

        const periodJoins = await prisma.memberInvite.findMany({
          where: {
            guildId,
            inviteCode: code,
            joinedAt: { gte: startDate },
          },
        });

        const totalJoined = periodJoins.length;
        const totalLeft = periodJoins.filter((j) => j.leftAt !== null).length;
        const totalStayed = totalJoined - totalLeft;

        const countsByDate = new Map<string, number>();
        for (const join of periodJoins) {
          const dateKey = join.joinedAt.toISOString().slice(0, 10);
          countsByDate.set(dateKey, (countsByDate.get(dateKey) || 0) + 1);
        }

        const labels: string[] = [];
        const counts: number[] = [];
        for (let i = 0; i < days; i++) {
          const d = new Date(startDate);
          d.setDate(startDate.getDate() + i);
          const dateKey = d.toISOString().slice(0, 10);
          labels.push(dateKey);
          counts.push(countsByDate.get(dateKey) || 0);
        }

        const joins = await prisma.memberInvite.findMany({
          where: { guildId, inviteCode: code },
          orderBy: { joinedAt: 'desc' },
        });

        // Arrivées et départs jour par jour, sur la période et celle d'avant
        // (même longueur) : les courbes de la fiche, comparaison en pointillé.
        const dayIndex = (date: Date, from: Date) => Math.floor((date.getTime() - from.getTime()) / 86_400_000);
        const previousStart = new Date(startDate.getTime() - days * 86_400_000);
        const perDay = (dates: Array<Date | null>, from: Date) => {
          const out = new Array<number>(days).fill(0);
          for (const date of dates) {
            if (!date) continue;
            const i = dayIndex(date, from);
            if (i >= 0 && i < days) out[i] += 1;
          }
          return out;
        };
        const series = {
          departures: perDay(joins.map((j) => j.leftAt), startDate),
          previousArrivals: perDay(joins.map((j) => j.joinedAt), previousStart),
          previousDepartures: perDay(joins.map((j) => j.leftAt), previousStart),
        };

        const userIds = joins.map((j) => j.userId);
        const profiles = await prisma.memberProfile.findMany({
          where: { guildId, userId: { in: userIds } },
        });
        const profileMap = new Map(profiles.map((p) => [p.userId, p]));

        const enrichedJoins = joins.map((j) => {
          const p = profileMap.get(j.userId);
          return {
            userId: j.userId,
            userTag: p?.username || p?.userTag || `Utilisateur ${j.userId}`,
            joinedAt: j.joinedAt,
            leftAt: j.leftAt,
            avatarUrl: p?.avatarUrl || null,
            accountCreatedAt: p?.accountCreatedAt || null,
            messageCount: p?.messageCount ?? 0,
            ghostStatus: p?.ghostStatus || null,
            isBot: p?.isBot ?? false,
          };
        });

        // Blocs analytiques calculés sur tout l'historique du code, pas
        // seulement la période affichée : la rétention à 30 jours n'a pas de
        // sens si on tronque les arrivées à la fenêtre courante.
        const { getInviteInsights } = await import('../../../services/analytics/inviteDetailService.js');
        const timezone = await resolveViewTimezone((c.req.query('tz') ?? null), guildId);
        const insights = await getInviteInsights(guildId, code, joins, labels, counts, timezone);

        // Renvoie vers la fiche serveur : cette invitation est-elle celle par défaut ?
        const { resolveDefaultInvite } = await import('../../../services/analytics/serverProfileService.js');
        const defaultInvite = await resolveDefaultInvite(client, guildId).catch(() => null);
        const guild = client.guilds.cache.get(guildId);
        const serverBannerUrl = guild?.bannerURL({ size: 1024 })
          ?? guild?.discoverySplashURL({ size: 1024 })
          ?? guild?.splashURL({ size: 1024 })
          ?? null;

        return send(c, {
          invite,
          serverBannerUrl,
          defaultInvite: defaultInvite ? { ...defaultInvite, isThis: defaultInvite.code === code } : null,
          trend: {
            totalJoined,
            totalLeft,
            totalStayed,
            labels,
            counts,
            ...series,
          },
          joins: enrichedJoins,
          ...insights,
        });
      } catch (err) {
        logger.error('InvitationsAPI', `Error fetching invite details for ${code}:`, err);
        return fail(c, err, "Erreur lors de la récupération des détails de l'invitation", 'InvitationsAPI');
      }
    }

    // PUT /api/dashboard/guilds/:guildId/invitations/:code/source
    if (method === 'PUT' && sub === 'source' && true) {
      try {
        const body = await readBody<{ sourceLabel?: string | null }>(c);
        if (!body || (body.sourceLabel !== null && typeof body.sourceLabel !== 'string')) {
          return send(c, { error: 'Nom de provenance invalide' }, 400);
        }

        const sourceLabel = body.sourceLabel?.trim() || null;
        if (sourceLabel && sourceLabel.length > 60) {
          return send(c, { error: 'Le nom de provenance est limité à 60 caractères' }, 400);
        }

        const invite = await prisma.guildInvite.findUnique({ where: { code } });
        if (!invite || invite.guildId !== guildId) {
          return send(c, { error: 'Invitation introuvable' }, 404);
        }

        const updatedInvite = await prisma.guildInvite.update({
          where: { code },
          data: { sourceLabel },
        });

        await pushAudit(guildId, {
          user: auditUser,
          action: 'Provenance invitation',
          context: getGuildName(client, guildId),
          module: 'Invitations',
          eventType: 'Settings',
          details: sourceLabel
            ? `L'invitation ${code} est maintenant attribuée à la provenance « ${sourceLabel} ».`
            : `La provenance de l'invitation ${code} a été retirée.`,
          channelId: null,
        });

        return send(c, { ok: true, invite: updatedInvite });
      } catch (err) {
        logger.error('InvitationsAPI', `Error updating invite source for ${code}:`, err);
        return fail(c, err, "Erreur lors de la modification de la provenance", 'InvitationsAPI');
      }
    }

    // PUT /api/dashboard/guilds/:guildId/invitations/:code/suspend
    if (sub === 'suspend') {
      if (method === 'PUT') {
        try {
          const body = await readBody<{ suspended: boolean }>(c);
          const suspended = !!body?.suspended;

          const invite = await prisma.guildInvite.findUnique({
            where: { code },
          });
          if (!invite || invite.guildId !== guildId) {
            return send(c, { error: 'Invitation introuvable' }, 404);
          }

          const updatedInvite = await prisma.guildInvite.update({
            where: { code },
            data: { isSuspended: suspended },
          });

          await pushAudit(guildId, {
            user: auditUser,
            action: suspended ? 'Suspension invitation' : 'Restauration invitation',
            context: getGuildName(client, guildId),
            module: 'Invitations',
            eventType: 'Manuel',
            details: `L'invitation ${code} a été ${suspended ? 'suspendue' : 'restaurée'}.`,
            channelId: null,
          });

          return send(c, { ok: true, invite: updatedInvite });
        } catch (err) {
          logger.error('InvitationsAPI', `Error toggling invite suspension for ${code}:`, err);
          return fail(c, err, "Erreur lors de la modification de l'invitation", 'InvitationsAPI');
        }
      }
    }

    // DELETE /api/dashboard/guilds/:guildId/invitations/:code
    if (method === 'DELETE' && !sub) {
      try {
        const invite = await prisma.guildInvite.findUnique({
          where: { code },
        });
        if (!invite || invite.guildId !== guildId) {
          return send(c, { error: 'Invitation introuvable' }, 404);
        }

        const updatedInvite = await prisma.guildInvite.update({
          where: { code },
          data: { isDeleted: true },
        });

        const discordGuild = client.guilds.cache.get(guildId) || await client.guilds.fetch(guildId).catch(() => null);
        if (discordGuild) {
          const discordInvites = await discordGuild.invites.fetch().catch(() => null);
          const discordInvite = discordInvites?.get(code);
          if (discordInvite) {
            await discordInvite.delete('Supprimée via le dashboard Kotbo').catch(() => null);
          }
        }

        await pushAudit(guildId, {
          user: auditUser,
          action: 'Suppression invitation',
          context: getGuildName(client, guildId),
          module: 'Invitations',
          eventType: 'Manuel',
          details: `L'invitation ${code} a été marquée comme supprimée.`,
          channelId: null,
        });

        return send(c, { ok: true, invite: updatedInvite });
      } catch (err) {
        logger.error('InvitationsAPI', `Error deleting invite ${code}:`, err);
        return fail(c, err, "Erreur lors de la suppression de l'invitation", 'InvitationsAPI');
      }
    }

    // POST /api/dashboard/guilds/:guildId/invitations/:code/purge
    if (sub === 'purge') {
      if (method === 'POST') {
        try {
          const invite = await prisma.guildInvite.findUnique({
            where: { code },
          });
          if (!invite || invite.guildId !== guildId) {
            return send(c, { error: 'Invitation introuvable' }, 404);
          }

          const discordGuild = client.guilds.cache.get(guildId) || await client.guilds.fetch(guildId).catch(() => null);
          if (!discordGuild) {
            return send(c, { error: 'Serveur Discord introuvable' }, 404);
          }

          const activeJoins = await prisma.memberInvite.findMany({
            where: {
              guildId,
              inviteCode: code,
              leftAt: null,
            },
          });

          const { purgedCount, failedCount } = await kickJoinedMembers(
            discordGuild,
            activeJoins,
            `Purge de l'invitation ${code} par ${auditUser}`,
          );

          await pushAudit(guildId, {
            user: auditUser,
            action: 'Purge invitation',
            context: getGuildName(client, guildId),
            module: 'Invitations',
            eventType: 'Manuel',
            details: `Purge de l'invitation ${code} : ${purgedCount} membre(s) exclu(s)${failedCount > 0 ? `, ${failedCount} échec(s)` : ''}.`,
            channelId: null,
          });

          return send(c, { ok: true, purgedCount, failedCount });
        } catch (err) {
          logger.error('InvitationsAPI', `Error purging invite ${code}:`, err);
          return fail(c, err, "Erreur lors de la purge de l'invitation", 'InvitationsAPI');
        }
      }
    }
    return send(c, { error: 'Route introuvable' }, 404);
  });

  return router;
}

/**
 * Expulse un à un (API limitée en débit) les membres arrivés par `joins`, puis
 * marque partis d'un seul UPDATE ceux qui sont réellement sortis : expulsés, ou
 * déjà absents. Un membre épargné ou dont l'expulsion échoue reste présent, il
 * n'est ni compté ni marqué.
 */
async function kickJoinedMembers(
  guild: Guild,
  joins: Array<{ id: string; userId: string }>,
  reason: string,
  spare: (member: GuildMember) => boolean = () => false,
): Promise<{ purgedCount: number; failedCount: number }> {
  const now = new Date();
  const leftJoinIds: string[] = [];
  let purgedCount = 0;
  let failedCount = 0;
  for (const join of joins) {
    // Seul « Unknown Member » prouve un départ : une panne ou un délai dépassé
    // laisse le membre en place, compté en échec.
    const member = await guild.members.fetch(join.userId).catch((e: unknown) => {
      if (e instanceof DiscordAPIError && e.code === RESTJSONErrorCodes.UnknownMember) return null;
      logger.warn('InvitationsAPI', `Failed to fetch member ${join.userId}:`, e);
      return undefined;
    });
    if (member === undefined) {
      failedCount++;
      continue;
    }
    if (member) {
      if (spare(member)) continue;
      const kicked = await member.kick(reason).then(() => true, (e) => {
        logger.warn('InvitationsAPI', `Failed to kick member ${join.userId}:`, e);
        return false;
      });
      if (!kicked) {
        failedCount++;
        continue;
      }
      purgedCount++;
    }
    leftJoinIds.push(join.id);
  }
  if (leftJoinIds.length > 0) {
    await prisma.memberInvite.updateMany({ where: { id: { in: leftJoinIds } }, data: { leftAt: now } });
  }
  return { purgedCount, failedCount };
}

function detectionEvidencePayload(
  evidence: DetectionEvidence | null,
  altProfileByUserId: Map<string, { username: string | null; avatarUrl: string | null }>,
  discordMembers: Map<string, GuildMember>,
) {
  const suspectedAlts = (evidence?.suspectedAlts ?? []).slice(0, 5).map((altId) => {
    const altProfile = altProfileByUserId.get(altId) ?? null;
    const altDiscord = discordMembers.get(altId);
    return {
      userId: altId,
      username: altProfile?.username ?? altDiscord?.user?.username ?? null,
      avatarUrl: altProfile?.avatarUrl ?? resolveMemberAvatarUrl(altDiscord, 64),
    };
  });
  return {
    suspectedAlts,
    evidence: evidence ? {
      reasons: evidence.reasons.map(r => ({ type: r.type, label: r.label, score: r.score, matchedUserId: r.matchedUserId, detail: r.detail })),
      totalScore: evidence.totalScore,
    } : null,
  };
}

function isValidSnowflake(id: string): boolean {
  return /^\d{17,20}$/.test(id);
}

function isValidInviteCode(code: string): boolean {
  return /^[a-zA-Z0-9_-]{2,20}$/.test(code);
}
