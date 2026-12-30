import { Hono } from 'hono';
import type { Client } from 'discord.js';
import { logger } from '../../../utils/logger.js';
import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';

export function createAnalyticsRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';

  // POST /api/dashboard/guilds/:guildId/analytics/rescan-members
  router.post(`${base}/analytics/rescan-members`, ...guildRoute(client), async (c) => {
    const guildId = c.req.param('guildId')!;
    try {
      const body = await readBody<{ force?: boolean }>(c);
      const force = !!body?.force;

      const { startMemberScraping } = await import('../../../services/analytics/memberScraperService.js');
      const result = await startMemberScraping(client, guildId, force);
      if (result.status === 'ALREADY_RUNNING') {
        return send(c, { error: 'Une synchronisation est déjà en cours sur ce serveur.' }, 409);
      } else {
        return send(c, {
          ok: true,
          message: result.status === 'ALREADY_COMPLETED'
            ? 'Les membres sont déjà synchronisés.'
            : 'Scraping des membres lancé avec succès.',
        });
      }
    } catch (err) {
      logger.error('AnalyticsAPI', 'POST rescan-members error:', err);
      return fail(c, err, 'Erreur lors du lancement du scraping membres', 'AnalyticsAPI');
    }
  });

  return router;
}

