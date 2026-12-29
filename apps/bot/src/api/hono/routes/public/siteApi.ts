import { OpenAPIHono } from '@hono/zod-openapi';
import type { Context } from 'hono';
import type { Client } from 'discord.js';
import { isSiteModuleKey } from '@kotbo/shared';
import { readCustomEventSettings } from '@kotbo/shared';
import prisma from '../../../../utils/db.js';
import { cache } from '../../../../utils/cache.js';
import { logger } from '../../../../utils/logger.js';
import * as m from '../../../../lib/paraglide/messages.js';
import { optionalAuth } from '../../middleware/auth.js';
import { pickLocale, buildSiteCtx, renderPageMain, virtualDocument } from '../../../../services/site/sitePages.js';
import { findModuleNode, renderBlock } from '../../../../services/site/blocks/index.js';
import {
  canReadSite,
  checkPageAccess,
  getPublishedPageById,
  getSiteById,
  isSiteReachable,
  resolveSiteViewer,
  type SiteRecord,
  type SiteViewer,
} from '../../../../services/site/siteService.js';
import { normalizeSiteDocument, type SiteDocument } from '@kotbo/shared';
import { moderateMemberText } from '../../../../services/site/siteModeration.js';
import { toggleGiveawayParticipation } from '../../../../services/features/giveawayService.js';
import { SuggestionRefusedError, createSuggestion, voteOnSuggestion } from '../../../../services/features/suggestionService.js';
import { buyListing } from '../../../../services/economy/marketplaceService.js';
import { getAgentLockStatus, interruptAgent } from '../../../../services/site/siteAgentLock.js';
import { rewardParticipation } from '../../../../services/site/siteActivity.js';
import { claimDailyVisit, grantSiteReward } from '../../../../services/site/siteRewardService.js';
import { checkMemberVote, handleVoteWebhook, SiteVoteError } from '../../../../services/site/siteVoteService.js';
import { publishGuildSignal } from '../../../../services/site/siteLive.js';
import { updateSiteMemberSettings } from '../../../../services/site/siteMemberService.js';
import { getSitePulse, renderPulseInner } from '../../../../services/site/sitePulse.js';
import { getModuleStates } from '../../../../services/core/moduleGate.js';
import { isSiteJoinSource, recordSiteJoinClick } from '../../../../services/site/siteAnalyticsService.js';
import { publicErrorMessage } from '../../../../utils/publicError.js';

// ============================================================================
// API DU SCRIPT DES SITES COMMUNAUTAIRES
//
// Appelée par `site.js`, depuis l'origine du dashboard, avec le cookie de
// session (credentials: 'include'). Tout ce qui dépend du visiteur passe ici :
// identité, pages réservées, blocs rechargés avec son identité, actions,
// commentaires, tickets. Le site n'est servi qu'une fois publié et non
// suspendu ; chaque action revérifie le module concerné et l'appartenance au
// serveur.
// ============================================================================

const VIEWER_TTL_SECONDS = 30;
const limiter = new Map<string, number[]>();

function rateLimited(key: string, max: number, windowMs: number): boolean {
  const now = Date.now();
  const recent = (limiter.get(key) ?? []).filter((t) => now - t < windowMs);
  recent.push(now);
  limiter.set(key, recent);
  if (limiter.size > 50_000) {
    for (const [k, times] of limiter) if (times.every((t) => now - t >= 10 * 60_000)) limiter.delete(k);
  }
  return recent.length > max;
}

function clientIp(c: Context): string {
  const forwarded = c.req.header('x-forwarded-for');
  if (forwarded) return forwarded.split(',')[0].trim();
  return c.req.header('cf-connecting-ip') ?? c.req.header('x-real-ip') ?? 'unknown';
}

function localeOf(c: Context) {
  return pickLocale(new URLSearchParams(c.req.query()), c.req.header('accept-language') ?? null);
}

async function liveSite(c: Context): Promise<SiteRecord | null> {
  const site = await getSiteById(c.req.param('siteId') ?? '');
  return site && (await isSiteReachable(site)) ? site : null;
}

async function viewerFor(client: Client, c: Context, site: SiteRecord): Promise<SiteViewer | null> {
  const auth = c.var.authOptional;
  if (!auth) return null;
  return cache.wrap(`guild:${site.guildId}:site-viewer:${auth.userId}`, VIEWER_TTL_SECONDS, () => resolveSiteViewer(client, site.guildId, auth.userId));
}

/** Site des lectures du script (visiteur, pages réservées, blocs) ; les écritures restent sur `liveSite`. */
async function readableSite(client: Client, c: Context): Promise<SiteRecord | null> {
  const site = await getSiteById(c.req.param('siteId') ?? '');
  if (!site) return null;
  const reachable = await isSiteReachable(site);
  return canReadSite(site, reachable, reachable ? null : await viewerFor(client, c, site)) ? site : null;
}

async function readBody(c: Context): Promise<Record<string, unknown>> {
  try {
    const body = await c.req.json();
    return typeof body === 'object' && body !== null && !Array.isArray(body) ? (body as Record<string, unknown>) : {};
  } catch {
    return {};
  }
}

const str = (value: unknown, max: number) => (typeof value === 'string' ? value.trim().slice(0, max) : '');
const CUID = /^[a-z0-9]{20,32}$/;

/** Document d'une page pour le rechargement d'un bloc, après contrôle d'accès. */
async function blockDocument(site: SiteRecord, pageId: string, viewer: SiteViewer | null): Promise<SiteDocument | 'forbidden' | null> {
  const virtual = virtualDocument(pageId);
  if (virtual) return pageId === '_home' && site.homePageId ? null : virtual;
  if (!CUID.test(pageId)) return null;
  const page = await getPublishedPageById(site.id, pageId);
  if (!page) return null;
  if (checkPageAccess(page, viewer) !== 'allowed') return 'forbidden';
  return normalizeSiteDocument(page.publishedContent);
}

export function createSiteApiRouter(client: Client): OpenAPIHono {
  const app = new OpenAPIHono();

  app.use('/api/site/:siteId/*', optionalAuth);

  // ── Visiteur ──────────────────────────────────────────────────────────────
  app.get('/api/site/:siteId/viewer', async (c) => {
    const site = await readableSite(client, c);
    if (!site) return c.json({ error: 'Site introuvable' }, 404);
    const viewer = await viewerFor(client, c, site);
    // Première visite du jour d'un membre connecté : récompense et série.
    const reward = viewer?.isMember ? await claimDailyVisit(client, site.guildId, viewer.userId).catch(() => null) : null;
    return c.json({
      viewer: viewer
        ? { userId: viewer.userId, displayName: viewer.displayName, avatarUrl: viewer.avatarUrl, isMember: viewer.isMember, isStaff: viewer.isStaff, canManageSite: viewer.canManageSite }
        : null,
      // Seul qui gère le site apprend qu'un agent le modifie, et peut l'arrêter.
      agent: viewer?.canManageSite ? getAgentLockStatus(site.guildId) : null,
      reward,
    });
  });

  // ── Webhook de vote (top.gg) : le secret fait foi, pas la session ─────────
  app.post('/api/site-votes/webhook/:voteSiteId', async (c) => {
    const voteSiteId = c.req.param('voteSiteId') ?? '';
    if (!CUID.test(voteSiteId)) return c.json({ error: 'Introuvable' }, 404);
    if (rateLimited(`vote-webhook:${voteSiteId}`, 600, 60_000)) return c.json({ error: 'Trop de requêtes' }, 429);
    const outcome = await handleVoteWebhook(client, voteSiteId, c.req.header('authorization') ?? null, await readBody(c)).catch((err: unknown) => {
      logger.warn('SiteVote', `Webhook de vote en échec (${voteSiteId}) :`, err);
      return 'error' as const;
    });
    if (outcome === 'missing') return c.json({ error: 'Introuvable' }, 404);
    if (outcome === 'unauthorized') return c.json({ error: 'Secret invalide' }, 401);
    if (outcome === 'error') return c.json({ error: 'Erreur' }, 500);
    return c.json({ ok: true, outcome });
  });

  // ── Page lue jusqu'au bout (récompense, une fois par page) ────────────────
  app.post('/api/site/:siteId/read/:pageId', async (c) => {
    const site = await liveSite(c);
    if (!site) return c.json({ error: 'Introuvable' }, 404);
    const viewer = await viewerFor(client, c, site);
    if (!viewer?.isMember) return c.json({ reward: null });
    const pageId = c.req.param('pageId') ?? '';
    if (!CUID.test(pageId) || rateLimited(`read:${viewer.userId}`, 30, 60 * 60_000)) return c.json({ reward: null });
    const page = await getPublishedPageById(site.id, pageId);
    if (!page || page.kind === 'BLOG' || checkPageAccess(page, viewer) !== 'allowed') return c.json({ reward: null });
    const reward = await grantSiteReward(client, site.guildId, viewer.userId, 'READ', `read:${page.id}`).catch(() => null);
    return c.json({ reward });
  });

  // ── Réglages du membre : profil public, notifications ─────────────────────
  app.post('/api/site/:siteId/me/settings', async (c) => {
    const site = await liveSite(c);
    if (!site) return c.json({ error: 'Introuvable' }, 404);
    const o = { locale: localeOf(c) };
    const viewer = await viewerFor(client, c, site);
    if (!viewer) return c.json({ error: m.site_err_login({}, o) }, 401);
    if (!viewer.isMember) return c.json({ error: m.site_err_member_only({}, o) }, 403);
    const body = await readBody(c);
    const settings = await updateSiteMemberSettings(site.guildId, viewer.userId, { profileHidden: body.profileHidden, notifications: body.notifications });
    return c.json({ ok: true, settings, message: m.site_settings_saved({}, o) });
  });

  // ── Interrompre un agent depuis le site publié ────────────────────────────
  app.post('/api/site/:siteId/agent/interrupt', async (c) => {
    const site = await getSiteById(c.req.param('siteId') ?? '');
    if (!site) return c.json({ error: 'Introuvable' }, 404);
    const viewer = await viewerFor(client, c, site);
    if (!viewer) return c.json({ error: m.site_err_login({}, { locale: localeOf(c) }) }, 401);
    if (!viewer.canManageSite) return c.json({ error: 'Accès refusé' }, 403);
    return c.json({ agent: await interruptAgent(site.guildId, { id: viewer.userId, name: viewer.displayName }) });
  });

  // ── Page réservée ─────────────────────────────────────────────────────────
  app.get('/api/site/:siteId/pages/:pageId/content', async (c) => {
    const site = await readableSite(client, c);
    const pageId = c.req.param('pageId');
    if (!site || !CUID.test(pageId)) return c.json({ error: 'Introuvable' }, 404);
    const page = await getPublishedPageById(site.id, pageId);
    if (!page) return c.json({ error: 'Introuvable' }, 404);
    const viewer = await viewerFor(client, c, site);
    const access = checkPageAccess(page, viewer);
    if (access === 'login') return c.json({ error: m.site_err_login({}, { locale: localeOf(c) }) }, 401);
    if (access === 'denied') return c.json({ error: m.site_restricted_denied({}, { locale: localeOf(c) }) }, 403);
    const ctx = await buildSiteCtx({ client, query: new URLSearchParams(c.req.query()), acceptLanguage: c.req.header('accept-language') ?? null }, site, viewer, true);
    c.header('Cache-Control', 'private, no-store');
    return c.json({ html: await renderPageMain(ctx, page), title: page.publishedTitle ?? page.slug });
  });

  // ── Bloc rechargé ─────────────────────────────────────────────────────────
  app.get('/api/site/:siteId/blocks/:pageId/:index', async (c) => {
    const site = await readableSite(client, c);
    if (!site) return c.json({ error: 'Introuvable' }, 404);
    if (rateLimited(`block:${clientIp(c)}`, 240, 60_000)) return c.json({ error: m.site_err_too_many({}, { locale: localeOf(c) }) }, 429);
    const viewer = await viewerFor(client, c, site);
    const pageId = c.req.param('pageId');
    const index = Number.parseInt(c.req.param('index'), 10);
    const doc = await blockDocument(site, pageId, viewer);
    if (doc === 'forbidden') return c.json({ error: 'Accès refusé' }, 403);
    const node = doc && Number.isInteger(index) && index >= 0 ? findModuleNode(doc, index) : null;
    if (!node || !isSiteModuleKey(node.key)) return c.json({ error: 'Introuvable' }, 404);
    const ctx = await buildSiteCtx({ client, query: new URLSearchParams(c.req.query()), acceptLanguage: c.req.header('accept-language') ?? null }, site, viewer, true);
    c.header('Cache-Control', 'private, no-store');
    return c.json({ html: await renderBlock(ctx.block, node.key, node.config, { pageId, index }) });
  });

  // ── Clic sur « Rejoindre le Discord » ─────────────────────────────────────
  // Envoyé par `sendBeacon` (corps en text/plain) : compté sans cookie, comme les vues.
  app.post('/api/site/:siteId/join', async (c) => {
    const site = await liveSite(c);
    if (!site) return c.body(null, 204);
    const ip = clientIp(c);
    if (rateLimited(`join:${ip}`, 20, 60_000)) return c.body(null, 204);
    const body = await readBody(c);
    await recordSiteJoinClick({ siteId: site.id, guildId: site.guildId, source: isSiteJoinSource(body.source) ? body.source : 'other', ip, userAgent: c.req.header('user-agent') ?? null }).catch(() => null);
    return c.body(null, 204);
  });

  // ── Pouls ─────────────────────────────────────────────────────────────────
  // Public et identique pour tous : relu toutes les quinze secondes par chaque
  // page ouverte, il ne lit jamais le visiteur et se met en cache côté serveur.
  app.get('/api/site/:siteId/pulse', async (c) => {
    const site = await liveSite(c);
    if (!site) return c.json({ error: 'Introuvable' }, 404);
    if (rateLimited(`pulse:${clientIp(c)}`, 30, 60_000)) return c.json({ error: m.site_err_too_many({}, { locale: localeOf(c) }) }, 429);
    const guild = client.guilds.cache.get(site.guildId) ?? null;
    if (!guild) return c.json({ html: '' });
    const locale = localeOf(c);
    const block = { client, site, guild, locale, basePath: `/s/${site.slug}`, viewer: null, viewerKnown: false, moduleStates: await getModuleStates(site.guildId) };
    const pulse = await getSitePulse(block);
    c.header('Cache-Control', 'public, max-age=10');
    return c.json({ html: renderPulseInner(pulse, locale), at: pulse.at });
  });

  // ── Actions ───────────────────────────────────────────────────────────────
  app.post('/api/site/:siteId/actions/:action', async (c) => {
    const site = await liveSite(c);
    if (!site) return c.json({ error: 'Introuvable' }, 404);
    const o = { locale: localeOf(c) };
    const viewer = await viewerFor(client, c, site);
    if (!viewer) return c.json({ error: m.site_err_login({}, o) }, 401);
    if (!viewer.isMember) return c.json({ error: m.site_err_member_only({}, o) }, 403);
    if (rateLimited(`action:${viewer.userId}`, 30, 60_000)) return c.json({ error: m.site_err_too_many({}, o) }, 429);

    const body = await readBody(c);
    const id = str(body.id, 40);
    const { isModuleEnabled } = await import('../../../../services/core/moduleGate.js');
    const guildId = site.guildId;

    try {
      switch (c.req.param('action')) {
        case 'giveaway-toggle': {
          if (!(await isModuleEnabled(guildId, 'giveaways'))) return c.json({ error: m.site_err_unavailable({}, o) }, 403);
          if (!CUID.test(id)) return c.json({ error: m.site_err_invalid({}, o) }, 400);
          const guild = client.guilds.cache.get(guildId);
          const member = guild ? await guild.members.fetch(viewer.userId).catch(() => null) : null;
          const result = await toggleGiveawayParticipation(client, guildId, id, {
            userId: viewer.userId,
            roleIds: viewer.roleIds,
            accountCreatedAt: member?.user.createdAt ?? null,
            joinedAt: member?.joinedAt ?? null,
            guildName: guild?.name ?? '',
          });
          return result.ok ? c.json({ ok: true, joined: result.joined, message: result.message }) : c.json({ error: result.message }, result.reason === 'ended' ? 404 : 409);
        }
        case 'suggestion-vote': {
          if (!(await isModuleEnabled(guildId, 'suggestions'))) return c.json({ error: m.site_err_unavailable({}, o) }, 403);
          const dir = body.dir === 'down' ? 'down' : 'up';
          if (!CUID.test(id)) return c.json({ error: m.site_err_invalid({}, o) }, 400);
          const vote = await voteOnSuggestion(client, guildId, id, viewer.userId, dir);
          return vote.ok ? c.json({ ok: true }) : c.json({ error: m.site_err_not_found({}, o) }, 404);
        }
        case 'suggestion-create': {
          if (!(await isModuleEnabled(guildId, 'suggestions'))) return c.json({ error: m.site_err_unavailable({}, o) }, 403);
          const content = str(body.content, 2000);
          if (content.length < 5) return c.json({ error: m.site_err_invalid({}, o) }, 400);
          if (rateLimited(`suggest:${viewer.userId}`, 3, 10 * 60_000)) return c.json({ error: m.site_err_too_many({}, o) }, 429);
          const verdict = await moderateMemberText(guildId, content);
          if (!verdict.allowed) {
            logger.info('Site', `Suggestion refusée sur ${guildId} (${verdict.reason}) pour ${viewer.userId}`);
            return c.json({ error: m.site_err_refused({}, o) }, 422);
          }
          // Rôle, délai ou ancienneté : le motif, déjà rédigé dans la langue du serveur.
          const created = await createSuggestion(guildId, viewer.userId, viewer.username, content, client).then(
            (suggestion) => ({ suggestion }),
            (error: unknown) => {
              if (error instanceof SuggestionRefusedError) return { refused: error.message };
              throw error;
            },
          );
          if ('refused' in created) return c.json({ error: created.refused }, 403);
          const { suggestion } = created;
          rewardParticipation(guildId, viewer.userId, `suggestion:${suggestion.id}`);
          return c.json({ ok: true, message: m.site_suggestion_sent({}, o) });
        }
        case 'event-register': {
          if (!(await isModuleEnabled(guildId, 'events'))) return c.json({ error: m.site_err_unavailable({}, o) }, 403);
          const event = CUID.test(id) ? await prisma.event.findFirst({ where: { id, guildId }, select: { id: true, type: true, status: true, formId: true, config: true } }) : null;
          if (!event) return c.json({ error: m.site_err_not_found({}, o) }, 404);
          if ((event.type !== 'CUSTOM' && event.type !== 'TOURNAMENT') || event.status !== 'PUBLISHED' || event.formId) return c.json({ error: m.site_err_event_closed({}, o) }, 409);
          // Un tournoi par équipes s'inscrit depuis Discord, où le capitaine choisit ses coéquipiers.
          if (event.type === 'TOURNAMENT') {
            const { readTournamentSettings } = await import('../../../../services/features/tournament/bracket.js');
            const { tournamentRegistrationBlocker } = await import('../../../../services/features/tournament/tournamentService.js');
            if (readTournamentSettings(event.config).teamSize > 1 || (await tournamentRegistrationBlocker(event))) return c.json({ error: m.site_err_event_closed({}, o) }, 409);
          }
          if (event.type === 'CUSTOM' && readCustomEventSettings(event.config).teamSize > 1) return c.json({ error: m.site_err_event_closed({}, o) }, 409);
          const created = await prisma.customEventRegistration
            .create({ data: { eventId: event.id, guildId, userId: viewer.userId, username: viewer.username, userTag: viewer.username } })
            .then(() => true)
            .catch(() => false);
          if (created) {
            rewardParticipation(guildId, viewer.userId, `event:${event.id}`);
            publishGuildSignal(guildId, 'module:events');
          }
          return created ? c.json({ ok: true, message: m.site_event_registered_ok({}, o) }) : c.json({ error: m.site_err_event_already({}, o) }, 409);
        }
        case 'vote-check': {
          if (!CUID.test(id)) return c.json({ error: m.site_err_invalid({}, o) }, 400);
          if (rateLimited(`vote:${viewer.userId}`, 10, 10 * 60_000)) return c.json({ error: m.site_err_too_many({}, o) }, 429);
          try {
            const result = await checkMemberVote(client, guildId, id, viewer.userId, clientIp(c) === 'unknown' ? null : clientIp(c));
            if (!result.verified) return c.json({ error: m.site_vote_not_found({}, o) }, 409);
            if (!result.counted) return c.json({ ok: true, message: m.site_vote_already({}, o) });
            const gains = [result.coins ? m.site_reward_coins({ count: result.coins }, o) : '', result.xp ? m.site_reward_xp({ count: result.xp }, o) : ''].filter(Boolean).join(' · ');
            return c.json({ ok: true, message: gains ? m.site_vote_counted_reward({ gains }, o) : m.site_vote_counted({}, o) });
          } catch (err) {
            if (err instanceof SiteVoteError) return c.json({ error: m.site_vote_unavailable({}, o) }, err.status as 400);
            throw err;
          }
        }
        case 'market-buy': {
          if (!(await isModuleEnabled(guildId, 'marketplace'))) return c.json({ error: m.site_err_unavailable({}, o) }, 403);
          if (!CUID.test(id)) return c.json({ error: m.site_err_invalid({}, o) }, 400);
          const result = await buyListing(guildId, viewer.userId, id);
          return result.success ? c.json({ ok: true, message: m.site_market_bought({}, o) }) : c.json({ error: result.reason?.translate(o.locale) ?? m.site_error_generic({}, o) }, 409);
        }
        default:
          return c.json({ error: m.site_err_invalid({}, o) }, 400);
      }
    } catch (err) {
      logger.error('SiteApi', `Action ${c.req.param('action')} en échec sur ${guildId} :`, err);
      return c.json({ error: publicErrorMessage(err, m.site_error_generic({}, o)) }, 500);
    }
  });

  return app;
}
