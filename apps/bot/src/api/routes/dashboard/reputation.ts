/**
 * Routes dashboard du module Réputation.
 *
 * - GET    /reputation?period=week|month|all  réglages, statistiques, classement
 * - GET    /reputation/votes                  historique paginé (period, userId, cursor)
 * - GET    /reputation/members/:userId        réputation d'un membre, pour sa fiche
 * - PATCH  /reputation/config                 réglages
 * - DELETE /reputation/votes/:id              retrait d'un vote abusif ou d'un ajustement
 * - POST   /reputation/adjustments            points donnés ou retirés par le staff
 * - POST   /reputation/reset                  remise à zéro d'un membre ou du serveur
 *
 * L'activation du module passe par la page Modules : la garde des segments
 * ferme déjà ces routes quand il est éteint. Le service prévient le dashboard
 * en temps réel à chaque écriture, qu'elle vienne d'ici ou de Discord.
 */
import { Hono } from 'hono';
import type { Client } from 'discord.js';
import {
  REPUTATION_ADJUSTMENT,
} from '@kotbo/shared';
import { logger } from '../../../utils/logger.js';
import { getGuildName, pushAudit } from '../../shared.js';
import {
  getMemberReputationSummary,
} from '../../../services/community/reputationService.js';
import { adjustRep, resetGuildRep, resetMemberRep, revokeRep } from '../../../services/community/reputationActions.js';
import { getMemberIdentities } from '../../../services/moderation/memberIdentityService.js';
import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';

const SNOWFLAKE_RE = /^\d{17,20}$/;
const ADJUSTMENT_REASON_MAX = 200;

/**
 * La réputation ne stocke que des identifiants : sans cette résolution, le
 * classement et l'historique affichent des suites de chiffres.
 */
async function identityResolver(client: Client, guildId: string, userIds: string[]) {
  const identities = await getMemberIdentities(client, guildId, [...new Set(userIds)]);
  const name = (userId: string) => identities.get(userId)?.displayName ?? null;
  return {
    name,
    avatar: (userId: string) => identities.get(userId)?.avatarUrl || null,
    /**
     * Désignation pour le journal d'audit : « pseudo (id) », ou l'id seul pour
     * un membre parti. L'id reste écrit : la fiche membre retrouve ses entrées
     * en le cherchant dans les détails.
     */
    label: (userId: string) => {
      const display = name(userId);
      return display ? `${display} (${userId})` : userId;
    },
  };
}

export function createReputationRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const gate = guildRoute(client);

  router.delete(`${base}/reputation/votes/:userId`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const access = c.var.effectiveAccess;
    const auditUser = `${user.username} (${user.userId})`;
    if (!access.canManageSettings) {
      return send(c, { error: 'Permissions insuffisantes' }, 403);
    }

    try {
      const vote = await revokeRep(client, guildId, c.req.param('userId'));
      if (!vote) {
        return send(c, { error: 'Vote introuvable' }, 404);
      }

      // Le vote est déjà retiré : un échec de résolution des pseudos ne doit
      // pas répondre une erreur, le journal garde alors les identifiants seuls.
      const who = await identityResolver(client, guildId, [vote.giverId, vote.receiverId]).catch(() => null);
      const label = (userId: string) => who?.label(userId) ?? userId;
      await pushAudit(guildId, {
        user: auditUser,
        action: 'Retrait d\'un vote de réputation',
        context: getGuildName(client, guildId),
        module: 'Réputation',
        eventType: 'Manuel',
        details: vote.kind === 'ADJUSTMENT'
          ? `Ajustement de ${vote.value} point(s) pour ${label(vote.receiverId)} retiré.`
          : `Vote de ${label(vote.giverId)} pour ${label(vote.receiverId)} retiré.`,
        channelId: null,
      });
      return send(c, { deleted: true });
    } catch (err) {
      logger.error('ReputationAPI', 'Error deleting reputation vote:', err);
      return fail(c, err, 'Erreur lors du retrait du vote', 'ReputationAPI');
    }
  });

  router.get(`${base}/reputation/members/:userId`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const userId = c.req.param('userId');
    if (!SNOWFLAKE_RE.test(userId)) {
      return send(c, { error: 'Identifiant de membre invalide' }, 400);
    }
    try {
      const summary = await getMemberReputationSummary(guildId, userId);
      const who = await identityResolver(client, guildId, summary.recent.map((entry) => entry.giverId));
      return send(c, {
        ...summary,
        recent: summary.recent.map((entry) => ({ ...entry, giverName: who.name(entry.giverId) })),
      });
    } catch (err) {
      logger.error('ReputationAPI', 'Error fetching member reputation:', err);
      return fail(c, err, 'Erreur lors de la récupération de la réputation du membre', 'ReputationAPI');
    }
  });

  router.post(`${base}/reputation/adjustments`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const access = c.var.effectiveAccess;
    const auditUser = `${user.username} (${user.userId})`;
    if (!access.canManageSettings) {
      return send(c, { error: 'Permissions insuffisantes' }, 403);
    }
    try {
      const body = await readBody<{ userId?: unknown; amount?: unknown; reason?: unknown }>(c);
      const userId = body?.userId;
      const amount = body?.amount;
      if (typeof userId !== 'string' || !SNOWFLAKE_RE.test(userId)) {
        return send(c, { error: 'Identifiant de membre invalide' }, 400);
      }
      if (typeof amount !== 'number' || !Number.isInteger(amount) || amount === 0
        || amount < REPUTATION_ADJUSTMENT.min || amount > REPUTATION_ADJUSTMENT.max) {
        return send(c, { error: `Le nombre de points doit être un entier non nul entre ${REPUTATION_ADJUSTMENT.min} et ${REPUTATION_ADJUSTMENT.max}` }, 400);
      }
      const rawReason = body?.reason ?? null;
      if (rawReason !== null && typeof rawReason !== 'string') {
        return send(c, { error: 'Le motif est invalide' }, 400);
      }
      const reason = typeof rawReason === 'string' ? rawReason.trim() || null : null;
      if (reason && reason.length > ADJUSTMENT_REASON_MAX) {
        return send(c, { error: `Le motif ne doit pas dépasser ${ADJUSTMENT_REASON_MAX} caractères` }, 400);
      }

      const result = await adjustRep(client, { guildId, staffId: user.userId, userId, amount, reason });
      if (!result.success) {
        return send(c, { error: `Le membre n'a que ${result.total} point(s) : impossible de descendre sous zéro`, total: result.total }, 409);
      }

      const who = await identityResolver(client, guildId, [userId]).catch(() => null);
      await pushAudit(guildId, {
        user: auditUser,
        action: 'Ajustement de réputation',
        context: getGuildName(client, guildId),
        module: 'Réputation',
        eventType: 'Manuel',
        details: `${amount > 0 ? `+${amount}` : amount} point(s) pour ${who?.label(userId) ?? userId} (${result.before} → ${result.after})${reason ? `, motif : ${reason}` : ''}.`,
        channelId: null,
      });
      return send(c, { before: result.before, after: result.after });
    } catch (err) {
      logger.error('ReputationAPI', 'Error adjusting reputation:', err);
      return fail(c, err, 'Erreur lors de l\'ajustement', 'ReputationAPI');
    }
  });

  router.post(`${base}/reputation/reset`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const access = c.var.effectiveAccess;
    const auditUser = `${user.username} (${user.userId})`;
    if (!access.canManageSettings) {
      return send(c, { error: 'Permissions insuffisantes' }, 403);
    }
    try {
      const body = await readBody<{ scope?: unknown; userId?: unknown }>(c);
      const scope = body?.scope;

      if (scope === 'member') {
        const userId = body?.userId;
        if (typeof userId !== 'string' || !SNOWFLAKE_RE.test(userId)) {
          return send(c, { error: 'Identifiant de membre invalide' }, 400);
        }
        const removed = await resetMemberRep(client, guildId, userId);
        const who = await identityResolver(client, guildId, [userId]).catch(() => null);
        await pushAudit(guildId, {
          user: auditUser,
          action: 'Remise à zéro de la réputation d\'un membre',
          context: getGuildName(client, guildId),
          module: 'Réputation',
          eventType: 'Manuel',
          details: `Réputation de ${who?.label(userId) ?? userId} remise à zéro (${removed} ligne(s) retirée(s)).`,
          channelId: null,
        });
        return send(c, { removed });
      }

      if (scope === 'guild') {
        const { count, members } = await resetGuildRep(client, guildId);
        await pushAudit(guildId, {
          user: auditUser,
          action: 'Remise à zéro de la réputation du serveur',
          context: getGuildName(client, guildId),
          module: 'Réputation',
          eventType: 'Manuel',
          details: `Toute la réputation du serveur remise à zéro : ${count} ligne(s), ${members} membre(s).`,
          channelId: null,
        });
        return send(c, { removed: count, members });
      }

      return send(c, { error: 'Portée de remise à zéro invalide' }, 400);
    } catch (err) {
      logger.error('ReputationAPI', 'Error resetting reputation:', err);
      return fail(c, err, 'Erreur lors de la remise à zéro', 'ReputationAPI');
    }
  });

  return router;
}

