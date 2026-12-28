import { Hono } from 'hono';
import type { Client } from 'discord.js';
import { logger } from '../../../utils/logger.js';
import {
  resolveHealthAlert,
  createSplitChannel,
  archiveChannel,
  restoreArchivedChannel,
  applyHealthAlert,
} from '../../../services/analytics/channelHealthService.js';
import { fail, guildRoute, readLenientBody, send } from '../../hono/dashboard/kit.js';

export function createChannelHealthRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId/channel-health';
  const gate = guildRoute(client);

  router.post(`${base}/alerts/:alertId/resolve`, ...gate, async (c) => {
    try {
      const body = await readLenientBody<{ action: string; note?: string }>(c);
      if (!['APPLIED', 'DISMISSED'].includes(body.action)) {
        return send(c, { error: 'Action invalide (APPLIED ou DISMISSED)' }, 400);
      }
      if (body.action === 'APPLIED') {
        const result = await applyHealthAlert(
          client,
          c.req.param('guildId'),
          c.req.param('alertId'),
          c.var.dashboardUser.userId,
          body.note,
        );
        if (result === 'applied') return send(c, { ok: true });
        if (result === 'not_found') return send(c, { error: 'Alerte introuvable' }, 404);
        if (result === 'not_pending') return send(c, { error: 'Cette alerte a déjà été traitée' }, 409);
        return send(c, { error: 'Impossible d\'appliquer cette alerte' }, 500);
      }
      const success = await resolveHealthAlert(
        c.req.param('guildId'),
        c.req.param('alertId'),
        body.action as 'APPLIED' | 'DISMISSED',
        c.var.dashboardUser.userId,
        body.note,
      );
      return success ? send(c, { ok: true }) : send(c, { error: 'Alerte introuvable' }, 404);
    } catch (err) {
      logger.error('ChannelHealthAPI', 'Error resolving alert:', err);
      return fail(c, err, 'Erreur lors de la résolution', 'ChannelHealthAPI');
    }
  });

  router.post(`${base}/split`, ...gate, async (c) => {
    try {
      const body = await readLenientBody<{ channelId: string }>(c);
      if (!body.channelId) return send(c, { error: 'channelId requis' }, 400);
      const newChannelId = await createSplitChannel(client, c.req.param('guildId'), body.channelId);
      return newChannelId
        ? send(c, { ok: true, channelId: newChannelId })
        : send(c, { error: 'Impossible de créer le salon' }, 500);
    } catch (err) {
      logger.error('ChannelHealthAPI', 'Error splitting channel:', err);
      return fail(c, err, 'Erreur lors du split', 'ChannelHealthAPI');
    }
  });

  router.post(`${base}/archive`, ...gate, async (c) => {
    try {
      const body = await readLenientBody<{ channelId: string }>(c);
      if (!body.channelId) return send(c, { error: 'channelId requis' }, 400);
      const success = await archiveChannel(client, c.req.param('guildId'), body.channelId);
      return success ? send(c, { ok: true }) : send(c, { error: 'Impossible d\'archiver le salon' }, 500);
    } catch (err) {
      logger.error('ChannelHealthAPI', 'Error archiving channel:', err);
      return fail(c, err, 'Erreur lors de l\'archivage', 'ChannelHealthAPI');
    }
  });

  router.post(`${base}/archives/:channelId/restore`, ...gate, async (c) => {
    try {
      const result = await restoreArchivedChannel(
        client,
        c.req.param('guildId'),
        c.req.param('channelId'),
        c.var.dashboardUser.userId,
      );
      if (result === 'restored') return send(c, { ok: true });
      if (result === 'not_found') return send(c, { error: 'Ce salon n\'est pas dans les archives de Kotbo' }, 404);
      if (result === 'channel_gone') return send(c, { error: 'Ce salon n\'existe plus sur Discord' }, 404);
      return send(c, { error: 'Impossible de restaurer le salon' }, 500);
    } catch (err) {
      logger.error('ChannelHealthAPI', 'Error restoring channel:', err);
      return fail(c, err, 'Erreur lors de la restauration', 'ChannelHealthAPI');
    }
  });

  return router;
}
