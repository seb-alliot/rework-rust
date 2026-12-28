import type { Client } from 'discord.js';
import { Hono } from 'hono';
/** Routes dashboard du module `regulation`. */
import { publishOrUpdateRegulationMessage } from '../../../../services/staff/regulationService.js';
import { logger } from '../../../../utils/logger.js';
import { getGuildName, pushAudit } from '../../../shared.js';

import { auditUserOf, guildRoute, send } from '../../../hono/dashboard/kit.js';
import { publicErrorMessage } from '../../../../utils/publicError.js';
export function createRegulationRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const gate = guildRoute(client);

  router.post(`${base}/regulation/publish`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const auditUser = auditUserOf(c);
    try {
      const result = await publishOrUpdateRegulationMessage(client, guildId);

      await pushAudit(guildId, {
        user: auditUser,
        action: result.mode === 'updated' ? 'Actualisation règlement' : 'Publication règlement',
        context: getGuildName(client, guildId),
        module: 'Règlement',
        eventType: 'Manuel',
        details: result.mode === 'updated'
            ? `Règlement mis à jour dans le salon de publication (${result.messageIds.length} message(s)).`
            : `Règlement publié dans le salon de publication (${result.messageIds.length} message(s)).`,
        channelId: null
      });

      return send(c, {
        ok: true,
        mode: result.mode,
        messageId: result.messageId,
        messageIds: result.messageIds,
      });
    } catch (error) {
      logger.error('RegulationAPI', `Erreur lors de la publication du règlement pour la guilde ${guildId}:`, error);
      return send(c, {
        error: publicErrorMessage(error, 'Impossible de publier le règlement.'),
      }, 400);
    }
  });

  return router;
}

