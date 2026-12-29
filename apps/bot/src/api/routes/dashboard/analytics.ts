import { Hono, type Context } from 'hono';
import { createMiddleware } from 'hono/factory';
import { Client } from 'discord.js';
import { logger } from '../../../utils/logger.js';
import { cache } from '../../../utils/cache.js';
import {
  splitPath,
} from '../../shared.js';
import { resolveViewTimezone } from '../../../utils/timezone.js';
import { canViewFeatureSection } from './featureGate.js';
import { applyFreeAnalyticsLimits } from './analyticsFreeTier.js';
import { getGuildPlan } from '../../../services/system/planService.js';
import { getModuleChoice } from '../../../services/ai/aiAccess.js';
import { AI_REPORT_MAX_CHARS, writeAnalyticsReport } from '../../../services/analytics/analyticsAiReport.js';
import { UserFacingError } from '../../../utils/userFacingError.js';
import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';

declare module 'hono' {
  interface ContextVariableMap {
    /** Paramètres de la requête, bornés par l'offre gratuite. */
    analyticsQuery: URLSearchParams;
  }
}

export function createAnalyticsRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  // Offre gratuite : analyses payantes refusées, période et filtres bornés.
  const analyticsPlan = createMiddleware(async (c, next) => {
    const query = new URL(c.req.url).searchParams;
    if ((await getGuildPlan(c.req.param('guildId')!)) === 'FREE' && !applyFreeAnalyticsLimits(splitPath(c.req.path), c.req.method, query)) {
      return send(c, { error: 'plan_required', message: "Cette analyse fait partie de l'offre Plus." }, 402);
    }
    c.set('analyticsQuery', query);
    await next();
  });
  const gate = [...guildRoute(client), analyticsPlan] as const;

  // POST …/analytics/ai-report : le commentaire rédigé par IA du mini rapport Ctrl J.
  // Reçoit les chiffres déjà calculés, membres pseudonymisés par le dashboard. `report` nul : IA éteinte ou offre gratuite.
  router.post(`${base}/analytics/ai-report`, ...gate, async (c) => {
    const guildId = c.req.param('guildId')!;
    try {
      if (!(await canViewFeatureSection(client, guildId, c.var.effectiveAccess, c.var.dashboardUser.userId, 'analytics'))) {
        return send(c, { error: 'Accès à Analytics requis.' }, 403);
      }
      if ((await getGuildPlan(guildId)) === 'FREE' || (await getModuleChoice(guildId, 'analytics')) === 'off') {
        return send(c, { report: null });
      }
      const body = await readBody<{ digest?: unknown; locale?: unknown }>(c);
      const digest = typeof body?.digest === 'string' ? body.digest.replace(/<\/?rapport>/gi, '').trim() : '';
      if (!digest || digest.length > AI_REPORT_MAX_CHARS) return send(c, { error: 'Message invalide' }, 400);
      return send(c, { report: await writeAnalyticsReport(guildId, digest, body?.locale === 'en' ? 'en' : 'fr') });
    } catch (err) {
      if (err instanceof UserFacingError) return send(c, { error: err.message }, 400);
      return fail(c, err, "Rédaction du rapport impossible", 'AnalyticsAPI');
    }
  });

  // POST /api/dashboard/guilds/:guildId/analytics/rescan-members
  router.post(`${base}/analytics/rescan-members`, ...gate, async (c) => {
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

  // GET …/analytics/activity/{hourly|rankings|breakdown} : pas horaire,
  // classements filtrés et ventilation des vues Messages et Vocal.
  router.get(`${base}/analytics/activity/:view{hourly|rankings|breakdown}`, ...gate, async (c) => {
    const guildId = c.req.param('guildId')!;
    const q = c.var.analyticsQuery;
    const service = await import('../../../services/analytics/contentAnalyticsService.js');
    const insights = await import('../../../services/analytics/activityInsightsService.js');
    const view = c.req.param('view');
    try {
      const range = service.parseRange(q);
      const scope = await service.resolveScope(client, guildId, q);
      const scopeKey = service.scopeCacheKey(scope, range);
      const metric = q.get('metric') === 'voice' ? 'voice' : 'messages';
      if (view === 'hourly') {
        const timezone = await resolveViewTimezone(q.get('tz'), guildId);
        return send(c, await cache.wrap(`guild:${guildId}:analytics:activity-hourly:${scopeKey}:${timezone}`, 120, () =>
          insights.getActivityHourly(guildId, range, scope, timezone)));
      } else if (view === 'rankings') {
        const dimension = q.get('dimension') === 'channels' ? 'channels' : 'members';
        const limit = Number.parseInt(q.get('limit') ?? '10', 10) || 10;
        const includeBots = q.get('includeBots') === '1';
        return send(c, await cache.wrap(`guild:${guildId}:analytics:rankings:${scopeKey}:${metric}:${dimension}:${limit}:${includeBots ? 'b' : ''}`, 120, () =>
          insights.getActivityRankings(client, guildId, range, scope, metric, dimension, limit, includeBots)));
      } else {
        const dimension = q.get('dimension') === 'category' ? 'category' : 'channel';
        return send(c, await cache.wrap(`guild:${guildId}:analytics:breakdown:${scopeKey}:${metric}:${dimension}`, 120, () =>
          insights.getActivityBreakdown(client, guildId, range, scope, metric, dimension)));
      }
    } catch (err) {
      logger.error('AnalyticsAPI', `Erreur analytics (activity/${view}):`, err);
      return fail(c, err, 'Erreur lors du calcul des statistiques', 'AnalyticsAPI');
    }
  });

  // GET …/analytics/audience/{engagement|cohorts|funnel|lifecycle} : membres et
  // rétention (DAU/WAU/MAU, cohortes d'activité, entonnoir, cycle de vie).
  router.get(`${base}/analytics/audience/:view{engagement|cohorts|funnel|lifecycle}`, ...gate, async (c) => {
    const guildId = c.req.param('guildId')!;
    const q = c.var.analyticsQuery;
    const service = await import('../../../services/analytics/contentAnalyticsService.js');
    const audience = await import('../../../services/analytics/audienceInsightsService.js');
    const view = c.req.param('view');
    try {
      const range = service.parseRange(q);
      const scope = await service.resolveScope(client, guildId, q);
      const scopeKey = service.scopeCacheKey(scope, range);
      const key = `guild:${guildId}:analytics:audience:${view}:${scopeKey}`;
      if (view === 'engagement') {
        return send(c, await cache.wrap(key, 600, () => audience.getEngagement(guildId, range, scope)));
      } else if (view === 'cohorts') {
        return send(c, await cache.wrap(key, 1800, () =>
          audience.getActivityCohorts(guildId, scope)));
      } else if (view === 'funnel') {
        return send(c, await cache.wrap(key, 600, () => audience.getOnboardingFunnel(client, guildId, range, scope)));
      } else {
        return send(c, await cache.wrap(key, 600, () => audience.getLifecycle(client, guildId, range, scope)));
      }
    } catch (err) {
      logger.error('AnalyticsAPI', `Erreur analytics (audience/${view}):`, err);
      return fail(c, err, 'Erreur lors du calcul des statistiques', 'AnalyticsAPI');
    }
  });

  // GET …/analytics/conversation/{responses|concentration|channel-health|network} :
  // temps de réponse, concentration de l'activité, santé des salons, réseau,
  // effet des mentions de masse.
  router.get(`${base}/analytics/conversation/:view{responses|concentration|channel-health|network|mentions}`, ...gate, async (c) => {
    const guildId = c.req.param('guildId')!;
    const q = c.var.analyticsQuery;
    const service = await import('../../../services/analytics/contentAnalyticsService.js');
    const conversation = await import('../../../services/analytics/conversationInsightsService.js');
    const view = c.req.param('view');
    try {
      const range = service.parseRange(q);
      const scope = await service.resolveScope(client, guildId, q);
      const scopeKey = service.scopeCacheKey(scope, range);
      const key = `guild:${guildId}:analytics:conversation:${view}:${scopeKey}`;
      if (view === 'mentions') {
        const { getMentionImpact } = await import('../../../services/analytics/massPingStatsService.js');
        return send(c, await cache.wrap(key, 300, () => getMentionImpact(client, guildId, range, scope)));
      } else if (view === 'responses') {
        return send(c, await cache.wrap(key, 300, () => conversation.getResponseTimes(client, guildId, range, scope)));
      } else if (view === 'concentration') {
        const metric = q.get('metric') === 'voice' ? 'voice' : 'messages';
        return send(c, await cache.wrap(`${key}:${metric}`, 600, () => conversation.getConcentration(guildId, range, scope, metric)));
      } else if (view === 'channel-health') {
        return send(c, await cache.wrap(`guild:${guildId}:analytics:conversation:channel-health:${range.start}:${range.end}`, 600, () =>
          conversation.getChannelHealthReport(client, guildId, range)));
      } else {
        return send(c, await cache.wrap(key, 600, () => conversation.getConversationNetwork(client, guildId, range, scope)));
      }
    } catch (err) {
      logger.error('AnalyticsAPI', `Erreur analytics (conversation/${view}):`, err);
      return fail(c, err, 'Erreur lors du calcul des statistiques', 'AnalyticsAPI');
    }
  });

  // GET …/analytics/{content|activity|channel-tree|filters}
  // Nouvelle page Analytics : période (`period` ou `startDate`/`endDate`) et
  // filtres (`channel`, `role`, `excludeStaff`, `userId`).
  const handleContent = async (c: Context) => {
    const guildId = c.req.param('guildId')!;
    const q = c.var.analyticsQuery;
    const service = await import('../../../services/analytics/contentAnalyticsService.js');
    const section = c.req.param('section');
    try {
      if (section === 'filters') {
        return send(c, await cache.wrap(`guild:${guildId}:analytics:filters`, 60, () => service.getFilterOptions(client, guildId)));
      }
      const range = service.parseRange(q);
      if (section === 'channel-tree') {
        return send(c, await cache.wrap(`guild:${guildId}:analytics:channel-tree:${range.start}:${range.end}`, 300, () =>
          service.getChannelTree(client, guildId, range)));
      }
      const scope = await service.resolveScope(client, guildId, q);
      const scopeKey = service.scopeCacheKey(scope, range);
      if (section === 'content') {
        return send(c, await cache.wrap(`guild:${guildId}:analytics:content:${scopeKey}`, 300, () =>
          service.getContentAnalytics(client, guildId, range, scope)));
      } else {
        const includeBots = q.get('includeBots') === '1';
        const insights = await import('../../../services/analytics/activityInsightsService.js');
        return send(c, await cache.wrap(`guild:${guildId}:analytics:activity:${scopeKey}:${includeBots ? 'b' : ''}`, 120, () =>
          insights.getActivityInsights(client, guildId, range, scope, includeBots)));
      }
    } catch (err) {
      logger.error('AnalyticsAPI', `Erreur analytics (${section}):`, err);
      return fail(c, err, 'Erreur lors du calcul des statistiques', 'AnalyticsAPI');
    }
  };
  router.get(`${base}/analytics/:section{content|activity|channel-tree|filters}`, ...gate, handleContent);

  return router;
}

