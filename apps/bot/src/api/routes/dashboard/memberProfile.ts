import { Hono, type Context } from 'hono';
import type { Client } from 'discord.js';
import { getCachedFeatureAccess } from './featureGate.js';
import { fail, guildRoute, send } from '../../hono/dashboard/kit.js';
import { searchMemberMessages } from '../../../services/moderation/memberMessageSearch.js';
import { checkRateLimit } from '../../shared/rateLimit.js';

/** Chaque recherche interroge Discord : plafond par personne et par serveur. */
const messageSearchRateLimiter = new Map<string, number[]>();

/**
 * Fiche membre complète :
 *   GET /members/:userId/summary   synthèse, signaux, statistiques d'activité
 *                                  et climat (Kotbo × AegisAI, si le module a servi)
 *   GET /members/:userId/timeline  chronologie, paginée par `before`
 *   GET /members/:userId/messages  recherche Discord (`q`, `offset`), réservée au staff
 *
 * Même droit que le dossier membre (`GET /members/:userId`) : la section
 * Membres du centre de gestion.
 */
export function createMemberProfileRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId/members/:userId';
  const gate = guildRoute(client, { invalidateCache: false });

  /** Droit de lecture et identifiant du membre, ou la réponse de refus. */
  async function resolveMember(c: Context): Promise<{ userId: string } | Response> {
    const guildId = c.req.param('guildId')!;
    // `access` et non `effectiveAccess` : la carte des droits est mise en cache
    // pour toutes les fonctionnalités (voir routes/dashboard.ts).
    const featureAccess = await getCachedFeatureAccess(client, guildId, c.var.access, c.var.dashboardUser.userId);
    const canViewMembers = c.var.effectiveAccess.canManageSettings || featureAccess?.members?.canView !== false;
    if (!canViewMembers) {
      return send(c, { error: 'Accès refusé. La section Membres ne vous est pas ouverte.', code: 'feature_denied', featureKey: 'members' }, 403);
    }
    const raw = c.req.param('userId')!;
    const userId = raw.startsWith('!') ? raw.slice(1) : raw;
    if (!/^\d{17,20}$/.test(userId)) return send(c, { error: 'Identifiant de membre invalide.' }, 400);
    return { userId };
  }

  // Contenu de messages : même niveau que les journaux de messages (staff).
  router.get(`${base}/messages`, ...gate, async (c) => {
    const level = c.var.effectiveAccess.level;
    if (level !== 'admin' && level !== 'moderator') return send(c, { error: 'Accès refusé. Réservé au staff.' }, 403);
    const member = await resolveMember(c);
    if (member instanceof Response) return member;
    const guildId = c.req.param('guildId')!;
    const requesterId = c.var.dashboardUser.userId;
    if (!checkRateLimit(messageSearchRateLimiter, `${requesterId}:${guildId}`, 15, 60_000)) {
      return send(c, { error: 'Trop de recherches. Veuillez réessayer dans une minute.' }, 429);
    }
    try {
      const guild = client.guilds.cache.get(guildId);
      if (!guild) return send(c, { error: 'Serveur introuvable.' }, 404);
      return send(c, await searchMemberMessages(guild, requesterId, member.userId, {
        content: c.req.query('q')?.trim().slice(0, 1024),
        offset: Number(c.req.query('offset')),
      }));
    } catch (err) {
      return fail(c, err, 'Erreur lors de la recherche de messages', 'MemberProfileAPI');
    }
  });

  return router;
}
