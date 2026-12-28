import { Hono } from 'hono';
import { createMiddleware } from 'hono/factory';
import type { Client } from 'discord.js';
import prisma from '../../../utils/db.js';
import { cache } from '../../../utils/cache.js';
import { logger } from '../../../utils/logger.js';

import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';

/**
 * Global message search - Discord/Windows-style full-text search across every
 * message the bot has recorded for a guild (when message logging is enabled).
 *
 * Routes (all under /api/dashboard/guilds/:guildId/message-logs):
 *   GET    /search?q=&channelId=&authorId=&isBot=&hasAttachment=&includeDeleted=&from=&to=&limit=&offset=&order=
 *   GET    /channels                 → distinct channels present in the logs (for filters)
 *   DELETE /:messageLogId            → delete a single logged message (admin)
 *   DELETE ?channelId=&before=       → bulk delete logged messages (admin)
 */
export function createMessageLogsRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  // Message content can be sensitive → restrict to staff.
  const staffOnly = createMiddleware(async (c, next) => {
    const level = c.var.effectiveAccess.level;
    if (level !== 'admin' && level !== 'moderator') {
      return send(c, { error: 'Accès refusé. Réservé au staff.' }, 403);
    }
    await next();
  });
  const gate = [...guildRoute(client), staffOnly] as const;

  router.patch(`${base}/message-logs/config`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const access = c.var.effectiveAccess;
    if (access.level !== 'admin') {
      return send(c, { error: 'Seuls les administrateurs peuvent modifier la configuration.' }, 403);
    }
    try {
      const body = await readBody<{
        enabled?: boolean;
        retentionDays?: number;
        ignoredChannels?: string[];
        cacheEnabled?: boolean;
      }>(c);
      const data: Record<string, unknown> = {};
      if (typeof body?.enabled === 'boolean') data.messageLoggingEnabled = body.enabled;
      if (typeof body?.cacheEnabled === 'boolean') data.messageCacheEnabled = body.cacheEnabled;
      if (typeof body?.retentionDays === 'number' && Number.isFinite(body.retentionDays)) {
        data.messageLoggingRetentionDays = Math.min(Math.max(Math.floor(body.retentionDays), 0), 3650);
      }
      if (Array.isArray(body?.ignoredChannels)) {
        data.messageLoggingIgnoredChannels = body.ignoredChannels.filter((c) => typeof c === 'string');
      }
      if (Object.keys(data).length === 0) {
        return send(c, { error: 'Aucun champ valide fourni.' }, 400);
      }
      const updated = await prisma.guild.update({
        where: { id: guildId },
        data,
        select: {
          messageLoggingEnabled: true,
          messageLoggingRetentionDays: true,
          messageLoggingIgnoredChannels: true,
          messageLoggingStatus: true,
          messageCacheEnabled: true,
        },
      });

      // `getCachedGuild` sert les écouteurs de messages : sans purge, la liste
      // des salons ignorés ne prendrait effet qu'à l'expiration du cache.
      await cache.invalidateGuild(guildId);
      if (body?.cacheEnabled === false) {
        const { forgetSnipes } = await import('../../../services/moderation/messageSnipeCache.js');
        forgetSnipes(guildId);
      }

      if (body?.enabled === true) {
        const { startMessageLoggingBackfill } = await import('../../../services/features/messageLoggingScraperService.js');
        void startMessageLoggingBackfill(client, guildId);
      }

      return send(c, {
        enabled: updated.messageLoggingEnabled,
        retentionDays: updated.messageLoggingRetentionDays,
        ignoredChannels: updated.messageLoggingIgnoredChannels,
        status: updated.messageLoggingStatus,
        cacheEnabled: updated.messageCacheEnabled,
      });
    } catch (err) {
      logger.error('MessageLogsAPI', 'Erreur lors de la mise à jour de la configuration:', err);
      return fail(c, err, 'Erreur lors de la mise à jour de la configuration', 'MessageLogsAPI');
    }
  });

  return router;
}

