/** Routes dashboard du module `modules`. */
import { Hono } from 'hono';
import type { Client } from 'discord.js';
import { getModuleActivationStats, getModulePerformanceStats, getModuleStatsSummary, getModuleUsageStats, KOTBO_MODULES, type KotboModule } from '../../../../services/analytics/moduleStatsService.js';
import { logger } from '../../../../utils/logger.js';
import { fail, guildRoute, send } from '../../../hono/dashboard/kit.js';

export function createModuleToggleRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId/modules';

  // Statistiques des modules : déclarée avant `/:moduleId`, qui ne prend que PUT.
  router.get(`${base}/stats`, ...guildRoute(client), async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const moduleName = (c.req.query('moduleName') as KotboModule | undefined) ?? undefined;
      const startDate = c.req.query('startDate') || undefined;
      const endDate = c.req.query('endDate') || undefined;
      const period = c.req.query('period');
      const periodDays = period ? parseInt(period) : 30;

      if (c.req.query('summary') === 'true') {
        return send(c, await getModuleStatsSummary({ guildId, periodDays }));
      }
      const [activation, usage, performance] = await Promise.all([
        getModuleActivationStats(guildId),
        getModuleUsageStats({ guildId, moduleName, startDate, endDate, periodDays }),
        getModulePerformanceStats({ guildId, moduleName, startDate, endDate, periodDays }),
      ]);
      return send(c, { modules: KOTBO_MODULES, activation, usage, performance });
    } catch (err) {
      logger.error('ModulesAPI', 'Error fetching module stats:', err);
      return fail(c, err, 'Erreur interne du serveur', 'ModulesAPI');
    }
  });

  return router;
}
