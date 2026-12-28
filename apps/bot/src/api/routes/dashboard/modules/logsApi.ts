/**
 * Routes de la page Journaux (refonte) : activité agrégée, liste à curseur,
 * vues enregistrées et fiche de rôle. Préfixe : `/api/dashboard/guilds/:guildId/logs`.
 *
 * La garde `guildRoute` vérifie déjà l'accès au serveur ET la fonctionnalité
 * `logs` en lecture ; la source `staff` demande en plus la fonctionnalité
 * `activity`, comme l'état du dashboard.
 */
import { Hono } from 'hono';
import type { Context } from 'hono';
import type { Client } from 'discord.js';
import { isSensitiveLogAction, normalizeLogText, type LogMemberIdentity, type LogRoleCard, type LogSource } from '@kotbo/shared';
import prisma from '../../../../utils/db.js';
import { logger } from '../../../../utils/logger.js';
import { fail, guildRoute, send } from '../../../hono/dashboard/kit.js';
import { getCachedFeatureAccess } from '../featureGate.js';
import { DANGEROUS_PERMISSIONS } from '../../../../services/moderation/dangerousPermissions.js';
import { getMemberIdentities } from '../../../../services/moderation/memberIdentityService.js';
import {
  toLogEntry,
} from '../../../../services/logs/logsQueryService.js';

const SNOWFLAKE = /^\d{17,20}$/;

export function createLogsApiRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId/logs';
  const gate = guildRoute(client);

  /** Lecture permise pour la source demandée (`staff` = fonctionnalité « activity »). */
  async function maySeeSource(c: Context, source: LogSource): Promise<boolean> {
    const access = c.var.effectiveAccess;
    if (access.canManageSettings) return true;
    const rights = await getCachedFeatureAccess(client, c.req.param('guildId')!, access, c.var.dashboardUser.userId);
    return rights[source === 'staff' ? 'activity' : 'logs']?.canView !== false;
  }

  // ---- Vues enregistrées ---------------------------------------------------

  // ---- Fiche de rôle ------------------------------------------------------

  /** Fiche d'un rôle : droits lisibles, 4 premiers membres, 4 dernières entrées d'audit qui le citent. */
  router.get(`${base}/roles/:roleId`, ...gate, async (c) => {
    const guildId = c.req.param('guildId')!;
    const roleId = c.req.param('roleId')!;
    try {
      if (!SNOWFLAKE.test(roleId)) return send(c, { error: 'Rôle introuvable' }, 404);
      if (!(await maySeeSource(c, 'discord')) && !(await maySeeSource(c, 'staff'))) {
        return send(c, { error: 'Accès refusé. Votre rôle ne donne pas accès à cette section.' }, 403);
      }
      const guild = client.guilds.cache.get(guildId) ?? await client.guilds.fetch(guildId).catch(() => null);
      const role = guild?.roles.cache.get(roleId);
      if (!guild || !role) return send(c, { error: 'Rôle introuvable' }, 404);

      const en = c.req.query('locale') === 'en';
      const recent = await prisma.dashboardAuditLog.findMany({
        where: { guildId, details: { contains: roleId } },
        orderBy: [{ dateIso: 'desc' }, { id: 'desc' }],
        take: 4,
      });
      const since = Date.now() - 7 * 86_400_000;
      const permissionText = recent
        .filter((row) => row.dateIso.getTime() >= since && isSensitiveLogAction(row))
        .map((row) => normalizeLogText(`${row.action} ${row.details}`))
        .join(' ');

      const memberIds = [...role.members.keys()].slice(0, 4);
      const identities = memberIds.length ? await getMemberIdentities(client, guildId, memberIds) : new Map();
      const members: LogMemberIdentity[] = memberIds.map((id) => {
        const identity = identities.get(id);
        return {
          id,
          username: identity?.username ?? id,
          displayName: identity?.displayName ?? identity?.username ?? id,
          avatarUrl: identity?.avatarUrl ?? null,
          serverTag: identity?.serverTag ?? null,
          boostingSince: identity?.boostingSince ?? null,
        };
      });

      const card: LogRoleCard = {
        id: role.id,
        name: role.name,
        color: role.hexColor,
        position: role.position,
        positionCount: guild.roles.cache.size,
        memberCount: role.members.size,
        createdAt: role.createdAt.toISOString(),
        hoist: role.hoist,
        mentionable: role.mentionable,
        permissions: DANGEROUS_PERMISSIONS.map((p) => {
          const label = en ? p.labelEn : p.label;
          return {
            key: String(p.flag),
            label,
            granted: role.permissions.has(p.flag, false),
            recentlyChanged: permissionText.includes(normalizeLogText(p.label)) || permissionText.includes(normalizeLogText(p.labelEn)),
          };
        }),
        members,
        recentEntries: recent.map(toLogEntry),
      };
      return send(c, card);
    } catch (err) {
      logger.error('LogsApi', 'Erreur fiche de rôle :', err);
      return fail(c, err, 'Erreur lors de la récupération du rôle', 'LogsApi');
    }
  });

  return router;
}
