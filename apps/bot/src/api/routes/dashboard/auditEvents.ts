import { Hono } from 'hono';
import type { Client } from 'discord.js';
import { logger } from '../../../utils/logger.js';
import { getGuildName, safePushAudit } from '../../shared.js';
import {
  sanitizeAuditConfigPatch,
  upsertAuditConfig,
} from '../../../services/analytics/auditDiffService.js';
import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';

export function createAuditEventsRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId/audit-events';

  router.patch(`${base}/config`, ...guildRoute(client), async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    try {
      const body = await readBody(c);
      if (!body) return send(c, { error: 'Corps de requête manquant' }, 400);

      const patch = sanitizeAuditConfigPatch(body);
      if (Object.keys(patch).length === 0) return send(c, { error: 'Aucun champ valide à mettre à jour' }, 400);

      const config = await upsertAuditConfig(guildId, patch);
      await safePushAudit(guildId, {
        user: `${user.username ?? 'Inconnu'} (${user.userId})`,
        action: 'Mise à jour Audit structurel',
        context: getGuildName(client, guildId),
        module: 'Audit Logger',
        eventType: 'Manuel',
        details: `Actif: ${config.enabled}, rétention: ${config.retentionDays} jour(s).`,
        channelId: null,
      }, 'Mise à jour Audit structurel');

      return send(c, { config });
    } catch (err) {
      logger.error('AuditEventsAPI', 'Erreur PATCH config:', err);
      return fail(c, err, 'Erreur lors de la mise à jour de la configuration', 'AuditEventsAPI');
    }
  });

  return router;
}
