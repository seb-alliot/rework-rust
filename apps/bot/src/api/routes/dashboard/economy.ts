import { Hono, type Context } from 'hono';
import { createMiddleware } from 'hono/factory';
import type { ContentfulStatusCode } from 'hono/utils/http-status';
import type { Client } from 'discord.js';
import { logger } from '../../../utils/logger.js';
import { resolveMemberFeatureAccess } from '../../shared.js';
import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';
import {
  TowerError,
  previewTowerFloor,
} from '../../../services/features/rpg/rpgTowerService.js';
import {
  ClanTowerError,
} from '../../../services/features/rpg/rpgClanTowerService.js';

type DomainError = abstract new (...args: never[]) => Error & { status: number };

/** Erreur métier du RPG : son statut et son message valent réponse. */
function rpgFailure(c: Context, err: unknown, fallback: string, ...kinds: DomainError[]): Response {
  if (kinds.some((kind) => err instanceof kind)) {
    const known = err as Error & { status: number };
    return send(c, { error: known.message }, known.status as ContentfulStatusCode);
  }
  logger.error('EconomyAPI', fallback, err);
  return fail(c, err, fallback, 'EconomyAPI');
}

export function createEconomyRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  // Masquer la section dans la navigation ne suffit pas : l'API doit aussi
  // refuser un staff à qui le rôle interdit la page.
  const economyAccess = createMiddleware(async (c, next) => {
    const featureAccess = await resolveMemberFeatureAccess(client, c.req.param('guildId')!, c.var.effectiveAccess, c.var.dashboardUser.userId);
    if (!featureAccess.economy?.canView) {
      return send(c, { error: 'Accès refusé. Votre rôle ne donne pas accès à cette section.' }, 403);
    }
    await next();
  });
  const gate = [...guildRoute(client), economyAccess] as const;

  router.post(`${base}/economy/tower/preview`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const body = await readBody<{ layout?: unknown; floor?: unknown }>(c);
      if (!body) {
        return send(c, { error: 'Corps de requête manquant.' }, 400);
      }
      return send(c, { image: await previewTowerFloor(guildId, body) });
    } catch (err) {
      return rpgFailure(c, err, 'Erreur lors de l\'aperçu de l\'étage.', TowerError, ClanTowerError);
    }
  });

  return router;
}

