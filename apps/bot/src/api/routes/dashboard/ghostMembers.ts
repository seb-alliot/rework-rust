import { Hono, type Context } from 'hono';
import type { Client } from 'discord.js';
import { logger } from '../../../utils/logger.js';
import { getGuildName, safePushAudit } from '../../shared.js';
import {
  GHOST_STATUSES,
  PRUNABLE_STATUSES,
  GhostPruneValidationError,
  executeGhostPrune,
  listGhostMembers,
  previewGhostPrune,
  type GhostStatus,
} from '../../../services/analytics/ghostMembersService.js';
import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';

function parseStatus(raw: string | undefined): GhostStatus | undefined {
  if (!raw) return undefined;
  return GHOST_STATUSES.includes(raw as GhostStatus) ? (raw as GhostStatus) : undefined;
}

function parseTargetStatuses(raw: unknown): GhostStatus[] {
  if (!Array.isArray(raw)) return ['INACTIVE'];
  const statuses = raw.filter((s): s is GhostStatus =>
    typeof s === 'string' && PRUNABLE_STATUSES.includes(s as GhostStatus));
  return statuses.length > 0 ? statuses : ['INACTIVE'];
}

const auditUserOf = (c: Context) => `${c.var.dashboardUser.username ?? 'Inconnu'} (${c.var.dashboardUser.userId})`;

export function createGhostMembersRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId/ghost-members';
  const gate = guildRoute(client);

  const audit = (c: Context, action: string, details: string) => {
    const guildId = c.req.param('guildId')!;
    return safePushAudit(guildId, {
      user: auditUserOf(c),
      action,
      context: getGuildName(client, guildId),
      module: 'Ghost Members',
      eventType: 'Manuel',
      details,
      channelId: null,
    }, action);
  };

  // ?status=&page=&pageSize=&search=&onlyPrunable=
  router.get(`${base}/members`, ...gate, async (c) => {
    try {
      return send(c, await listGhostMembers(client, c.req.param('guildId'), {
        status: parseStatus(c.req.query('status')),
        search: c.req.query('search') ?? undefined,
        onlyPrunable: c.req.query('onlyPrunable') === 'true',
        page: Number(c.req.query('page')) || 1,
        pageSize: Number(c.req.query('pageSize')) || 50,
      }));
    } catch (err) {
      logger.error('GhostMembersAPI', 'Erreur GET membres:', err);
      return fail(c, err, 'Erreur lors de la récupération des membres', 'GhostMembersAPI');
    }
  });

  // Étape 1 : prévisualisation
  router.post(`${base}/prune/preview`, ...gate, async (c) => {
    try {
      const body = await readBody<{ statuses?: unknown }>(c);
      return send(c, await previewGhostPrune(client, c.req.param('guildId'), {
        statuses: parseTargetStatuses(body?.statuses),
      }));
    } catch (err) {
      logger.error('GhostMembersAPI', 'Erreur prévisualisation prunage:', err);
      return fail(c, err, 'Erreur lors de la prévisualisation', 'GhostMembersAPI');
    }
  });

  // Étape 2 : expulsion confirmée
  router.post(`${base}/prune`, ...gate, async (c) => {
    try {
      const body = await readBody<{
        statuses?: unknown;
        userIds?: unknown;
        confirmCount?: unknown;
        reason?: unknown;
      }>(c);
      if (!body || !Array.isArray(body.userIds)) return send(c, { error: 'Liste de membres manquante' }, 400);

      const result = await executeGhostPrune(
        client,
        c.req.param('guildId'),
        {
          statuses: parseTargetStatuses(body.statuses),
          userIds: body.userIds.filter((id): id is string => typeof id === 'string'),
          confirmCount: typeof body.confirmCount === 'number' ? body.confirmCount : -1,
          reason: typeof body.reason === 'string' ? body.reason : undefined,
        },
        { userId: c.var.dashboardUser.userId, username: auditUserOf(c) },
      );

      await audit(
        c,
        'Prunage Ghost Members',
        `${result.successCount} membre(s) expulsé(s), ${result.failureCount} échec(s) sur ${result.totalTargeted} ciblé(s).`,
      );
      return send(c, result);
    } catch (err) {
      if (err instanceof GhostPruneValidationError) return send(c, { error: err.message }, 400);
      logger.error('GhostMembersAPI', 'Erreur exécution prunage:', err);
      return fail(c, err, 'Erreur lors du prunage', 'GhostMembersAPI');
    }
  });

  return router;
}
