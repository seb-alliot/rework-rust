import { Hono, type Context } from 'hono';
import { createMiddleware } from 'hono/factory';
import { Client } from 'discord.js';
import prisma, { prismaRead } from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';
import { cache } from '../../../utils/cache.js';
import {
  splitPath,
} from '../../shared.js';
import { resolveViewTimezone } from '../../../utils/timezone.js';
import { resolveOnlineMembersCount } from '../../../services/core/presenceDetectionService.js';
import { canViewFeatureSection } from './featureGate.js';
import { applyFreeAnalyticsLimits } from './analyticsFreeTier.js';
import { getGuildPlan } from '../../../services/system/planService.js';
import { getModuleChoice } from '../../../services/ai/aiAccess.js';
import { AI_REPORT_MAX_CHARS, writeAnalyticsReport } from '../../../services/analytics/analyticsAiReport.js';
import { UserFacingError } from '../../../utils/userFacingError.js';

export type LiveGuildCounts = {
  totalMembers: number;
  onlineNow: number;
  idleNow: number;
  dndNow: number;
  voiceNow: number;
  botsCount: number;
};

type LiveMemberLike = {
  user: { bot: boolean };
  presence?: { status?: string | null } | null;
  voice?: { channelId?: string | null } | null;
};

type LiveGuildLike = {
  memberCount: number;
  members: { cache: { values(): Iterable<LiveMemberLike> } };
};

/**
 * Compte les membres en ligne / idle / dnd / vocal "en direct" pour la carte
 * d'accueil du dashboard.
 *
 * Le cache discord.js n'est pas l'état de Discord : un cache vide (ou partiel,
 * juste après un redémarrage ou sur un gros serveur) veut dire "on ne sait pas",
 * pas "personne en ligne". `resolveOnlineMembersCount` (déjà testée, utilisée
 * par les snapshots d'activité) gère ce cas en retombant sur le compte
 * approximatif de l'API Discord ; on ne réinvente pas cette logique ici.
 * Les bots ne comptent ni dans le "en ligne" ni dans le "vocal".
 */
export async function resolveLiveGuildCounts(
  discordGuild: LiveGuildLike | null | undefined,
  fetchApproximatePresenceCount?: () => Promise<number | null | undefined>
): Promise<LiveGuildCounts> {
  if (!discordGuild) {
    return { totalMembers: 0, onlineNow: 0, idleNow: 0, dndNow: 0, voiceNow: 0, botsCount: 0 };
  }

  const totalMembers = discordGuild.memberCount ?? 0;
  const allMembers = [...discordGuild.members.cache.values()];
  const humans = allMembers.filter(m => !m.user.bot);

  const onlineFromCache = humans.filter(m => m.presence?.status === 'online').length;
  const onlineNow = await resolveOnlineMembersCount({
    totalMembers,
    onlineMembersFromCache: onlineFromCache,
    fetchApproximatePresenceCount,
  });

  const idleNow = humans.filter(m => m.presence?.status === 'idle').length;
  const dndNow = humans.filter(m => m.presence?.status === 'dnd').length;
  const voiceNow = humans.filter(m => !!m.voice?.channelId).length;
  const botsCount = allMembers.length - humans.length;

  return { totalMembers, onlineNow, idleNow, dndNow, voiceNow, botsCount };
}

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

  // …/analytics/annotations : notes datées posées sur les courbes. Tout lecteur
  // d'Analytics en pose ; l'auteur retire la sienne, un administrateur
  // n'importe laquelle. Le répartiteur laisse passer ces écritures sans
  // `canManageSettings` (cf. isAnalyticsAnnotationAction) : le droit de lecture
  // de la section est donc revérifié ici.
  const handleAnnotations = async (c: Context) => {
    const guildId = c.req.param('guildId')!;
    const user = c.var.dashboardUser;
    const access = c.var.effectiveAccess;
    const method = c.req.method;
    const q = c.var.analyticsQuery;
    const id = c.req.param('id');
    const insights = await import('../../../services/analytics/activityInsightsService.js');
    try {
      // Lire les notes demande le même droit que les écrire : sans ce contrôle, un rôle à
      // qui la page Analytics est interdite les lisait quand même.
      if (!access.canViewDashboard || !(await canViewFeatureSection(client, guildId, access, user.userId, 'analytics'))) {
        return send(c, { error: 'Accès à Analytics requis.' }, 403);
      }
      if (method === 'GET') {
        const { parseRange } = await import('../../../services/analytics/contentAnalyticsService.js');
        const range = parseRange(q);
        return send(c, await insights.listAnnotations(client, guildId, range.start, range.end));
      }
      if (method === 'POST' && !id) {
        const input = insights.validateAnnotation((await readBody<Record<string, unknown>>(c)) ?? {});
        if (typeof input === 'string') {
          return send(c, { error: input === 'invalid_date' ? 'Date invalide' : `Texte requis (${insights.ANNOTATION_LABEL_MAX} caractères au plus)` }, 400);
        }
        const created = await insights.createAnnotation(guildId, user.userId, input);
        if (created === 'too_many') return send(c, { error: 'Trop de notes sur ce serveur : supprime les plus anciennes.' }, 409);
        else return send(c, { id: created.id }, 201);
      }
      if (method === 'DELETE' && !!id) {
        const outcome = await insights.deleteAnnotation(guildId, id!, user.userId, access.canManageSettings);
        if (outcome === 'not_found') return send(c, { error: 'Note introuvable' }, 404);
        else if (outcome === 'forbidden') return send(c, { error: 'Seul l\'auteur ou un administrateur peut retirer cette note.' }, 403);
        else return send(c, { ok: true });
      }
    } catch (err) {
      logger.error('AnalyticsAPI', 'Erreur annotations:', err);
      return fail(c, err, 'Erreur sur les annotations', 'AnalyticsAPI');
    }
  };
  router.all(`${base}/analytics/annotations`, ...gate, handleAnnotations);

  // …/analytics/views[/:id] : vues enregistrées (onglet, période, filtres).
  // Chacun voit les siennes et celles partagées ; l'auteur retire la sienne,
  // un administrateur n'importe laquelle. Écriture ouverte aux lecteurs
  // d'Analytics (cf. isAnalyticsAnnotationAction), droit revérifié ici.
  const handleViews = async (c: Context) => {
    const guildId = c.req.param('guildId')!;
    const user = c.var.dashboardUser;
    const access = c.var.effectiveAccess;
    const method = c.req.method;
    const id = c.req.param('id');
    try {
      if (!access.canViewDashboard || !(await canViewFeatureSection(client, guildId, access, user.userId, 'analytics'))) {
        return send(c, { error: 'Accès à Analytics requis.' }, 403);
      }
      if (method === 'GET') {
        const views = await prismaRead.analyticsSavedView.findMany({
          where: { guildId, OR: [{ userId: user.userId }, { shared: true }] },
          orderBy: { createdAt: 'asc' },
          take: 100,
        });
        return send(c, views.map((v) => ({ ...v, mine: v.userId === user.userId })));
      }
      if (method === 'POST' && !id) {
        const body = (await readBody<Record<string, unknown>>(c)) ?? {};
        const name = typeof body.name === 'string' ? body.name.trim().slice(0, 60) : '';
        const payload = body.payload && typeof body.payload === 'object' ? body.payload : null;
        if (!name || !payload || JSON.stringify(payload).length > 4000) {
          return send(c, { error: 'Vue invalide' }, 400);
        }
        const count = await prisma.analyticsSavedView.count({ where: { guildId, userId: user.userId } });
        if (count >= 30) {
          return send(c, { error: '30 vues au plus par personne.' }, 409);
        }
        const view = await prisma.analyticsSavedView.create({
          data: { guildId, userId: user.userId, name, payload: payload as object, shared: body.shared === true },
        });
        return send(c, { ...view, mine: true }, 201);
      }
      if (method === 'DELETE' && !!id) {
        const view = await prisma.analyticsSavedView.findFirst({ where: { id: id!, guildId } });
        if (!view) return send(c, { error: 'Vue introuvable' }, 404);
        else if (view.userId !== user.userId && !access.canManageSettings) return send(c, { error: "Seul l'auteur ou un administrateur peut retirer cette vue." }, 403);
        else {
          await prisma.analyticsSavedView.delete({ where: { id: view.id } });
          return send(c, { ok: true });
        }
        return send(c, { error: 'Route introuvable' }, 404);
      }
    } catch (err) {
      logger.error('AnalyticsAPI', 'Erreur vues enregistrées:', err);
      return fail(c, err, 'Erreur sur les vues enregistrées', 'AnalyticsAPI');
    }
  };
  router.all(`${base}/analytics/views`, ...gate, handleViews);

  // …/analytics/alerts[/:id] et …/analytics/reports[/:id[/test]] : alertes sur
  // seuil et rapports planifiés. Lecture pour qui voit Analytics ; écriture
  // gardée par le répartiteur (droit de configuration).
  const handleAlerts = async (c: Context) => {
    const guildId = c.req.param('guildId')!;
    const user = c.var.dashboardUser;
    const method = c.req.method;
    const isAlerts = c.req.param('kind') === 'alerts';
    const id = c.req.param('id');
    try {
      if (isAlerts) {
        const alerts = await import('../../../services/analytics/analyticsAlertsService.js');
        if (method === 'GET' && !id) {
          const [rules, events] = await Promise.all([
            prismaRead.analyticsAlertRule.findMany({ where: { guildId }, orderBy: { createdAt: 'asc' } }),
            prismaRead.analyticsAlertEvent.findMany({ where: { guildId }, orderBy: { triggeredAt: 'desc' }, take: 50 }),
          ]);
          return send(c, { rules, events });
        }
        if ((method === 'POST' && !id) || (method === 'PUT' && (!!id && !c.req.param('tail')))) {
          const input = alerts.validateAlertRule((await readBody<Record<string, unknown>>(c)) ?? {});
          if (typeof input === 'string') {
            return send(c, { error: 'Règle invalide', field: input }, 400);
          }
          if (method === 'POST') {
            const count = await prisma.analyticsAlertRule.count({ where: { guildId } });
            if (count >= alerts.ALERT_RULES_PER_GUILD_MAX) {
              return send(c, { error: `${alerts.ALERT_RULES_PER_GUILD_MAX} alertes au plus par serveur.` }, 409);
            }
            const rule = await prisma.analyticsAlertRule.create({ data: { ...input, guildId, createdById: user.userId } });
            return send(c, rule, 201);
          } else {
            // Une règle modifiée repart de zéro : sa prochaine période sera évaluée.
            const updated = await prisma.analyticsAlertRule.updateMany({ where: { id: id!, guildId }, data: { ...input, lastPeriodKey: null } });
            return send(c, updated.count > 0 ? { ok: true } : { error: 'Alerte introuvable' }, updated.count > 0 ? 200 : 404);
          }
          return send(c, { error: 'Route introuvable' }, 404);
        }
        if (method === 'DELETE' && (!!id && !c.req.param('tail'))) {
          const deleted = await prisma.analyticsAlertRule.deleteMany({ where: { id: id!, guildId } });
          return send(c, deleted.count > 0 ? { ok: true } : { error: 'Alerte introuvable' }, deleted.count > 0 ? 200 : 404);
        }
      } else {
        const reports = await import('../../../services/analytics/analyticsReportService.js');
        if (method === 'GET' && !id) {
          return send(c, { schedules: await prismaRead.analyticsReportSchedule.findMany({ where: { guildId }, orderBy: { createdAt: 'asc' } }) });
        }
        if (method === 'POST' && c.req.param('tail') === 'test') {
          const sent = await reports.sendReportNow(client, id!, guildId);
          return send(c, sent ? { ok: true } : { error: 'Rapport non envoyé : vérifie le salon et les destinataires.' }, sent ? 200 : 422);
        }
        if ((method === 'POST' && !id) || (method === 'PUT' && (!!id && !c.req.param('tail')))) {
          const input = reports.validateReportSchedule((await readBody<Record<string, unknown>>(c)) ?? {});
          if (typeof input === 'string') {
            return send(c, { error: 'Rapport invalide', field: input }, 400);
          }
          const { resolveGuildTimezone } = await import('../../../utils/timezone.js');
          const nextRunAt = reports.computeNextRun(input, await resolveGuildTimezone(guildId), new Date());
          if (method === 'POST') {
            const count = await prisma.analyticsReportSchedule.count({ where: { guildId } });
            if (count >= reports.REPORT_SCHEDULES_PER_GUILD_MAX) {
              return send(c, { error: `${reports.REPORT_SCHEDULES_PER_GUILD_MAX} rapports au plus par serveur.` }, 409);
            }
            return send(c, await prisma.analyticsReportSchedule.create({ data: { ...input, nextRunAt, guildId, createdById: user.userId } }), 201);
          } else {
            const updated = await prisma.analyticsReportSchedule.updateMany({ where: { id: id!, guildId }, data: { ...input, nextRunAt } });
            return send(c, updated.count > 0 ? { ok: true } : { error: 'Rapport introuvable' }, updated.count > 0 ? 200 : 404);
          }
          return send(c, { error: 'Route introuvable' }, 404);
        }
        if (method === 'DELETE' && (!!id && !c.req.param('tail'))) {
          const deleted = await prisma.analyticsReportSchedule.deleteMany({ where: { id: id!, guildId } });
          return send(c, deleted.count > 0 ? { ok: true } : { error: 'Rapport introuvable' }, deleted.count > 0 ? 200 : 404);
        }
      }
    } catch (err) {
      logger.error('AnalyticsAPI', `Erreur ${isAlerts ? 'alertes' : 'rapports'}:`, err);
      return fail(c, err, 'Erreur lors de l\'enregistrement', 'AnalyticsAPI');
    }
  };
  router.all(`${base}/analytics/:kind{alerts|reports}`, ...gate, handleAlerts);
  router.all(`${base}/analytics/:kind{alerts|reports}/:id`, ...gate, handleAlerts);
  router.all(`${base}/analytics/:kind{alerts|reports}/:id/:tail`, ...gate, handleAlerts);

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

  // GET …/analytics/insights/{growth|moderation|staff|words} : analyses poussées
  // de Croissance, Modération, Staff et Contenu. Période seule.
  router.get(`${base}/analytics/insights/:view{growth|moderation|staff|words}`, ...gate, async (c) => {
    const guildId = c.req.param('guildId')!;
    const q = c.var.analyticsQuery;
    const service = await import('../../../services/analytics/contentAnalyticsService.js');
    const insights = await import('../../../services/analytics/sectionInsightsService.js');
    const view = c.req.param('view');
    try {
      const range = service.parseRange(q);
      const key = `guild:${guildId}:analytics:insights:${view}:${range.start}:${range.end}`;
      if (view === 'growth') {
        return send(c, await cache.wrap(key, 600, () => insights.getGrowthInsights(client, guildId, range)));
      } else if (view === 'moderation') {
        return send(c, await cache.wrap(key, 300, () => insights.getModerationTrends(client, guildId, range)));
      } else if (view === 'staff') {
        const timezone = await resolveViewTimezone(q.get('tz'), guildId);
        return send(c, await cache.wrap(`${key}:${timezone}`, 300, () => insights.getStaffInsights(client, guildId, range, timezone)));
      } else {
        return send(c, await cache.wrap(key, 900, () => insights.getRisingWords(guildId, range)));
      }
    } catch (err) {
      logger.error('AnalyticsAPI', `Erreur analytics (insights/${view}):`, err);
      return fail(c, err, 'Erreur lors du calcul des statistiques', 'AnalyticsAPI');
    }
  });

  // GET …/analytics/{content|activity|channel-tree|filters} et …/analytics/categories/:id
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
      if (section === 'categories') {
        const categoryId = c.req.param('categoryId')!;
        if (!/^\d{17,20}$/.test(categoryId)) {
          return send(c, { error: 'Identifiant de catégorie invalide' }, 400);
        }
        const data = await cache.wrap(`guild:${guildId}:analytics:category:${categoryId}:${range.start}:${range.end}`, 300, () =>
          service.getCategoryDetail(client, guildId, categoryId, range));
        if (!data) return send(c, { error: 'Catégorie introuvable' }, 404);
        else return send(c, data);
      }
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
  router.get(`${base}/analytics/:section{categories}/:categoryId`, ...gate, handleContent);

  return router;
}

