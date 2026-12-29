import { Hono, type Context } from 'hono';
import { createMiddleware } from 'hono/factory';
import type { ContentfulStatusCode } from 'hono/utils/http-status';
import type { Client } from 'discord.js';
import prisma from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';
import { getGuildName, pushAudit, resolveMemberFeatureAccess } from '../../shared.js';
import {
  grantTitle,
  revokeTitle,
  TitleError,
} from '../../../services/features/rpg/rpgTitleService.js';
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

/** Trace d'une action du staff sur le RPG. */
function rpgAudit(c: Context, client: Client, action: string, details: string) {
  const guildId = c.req.param('guildId')!;
  const user = c.var.dashboardUser;
  return pushAudit(guildId, {
    user: `${user.username} (${user.userId})`,
    action,
    context: getGuildName(client, guildId),
    module: 'Économie',
    eventType: 'Manuel',
    details,
    channelId: null
  });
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

  // POST   /api/dashboard/guilds/:guildId/economy/titles/:titleId/owners           { userId }
  // DELETE /api/dashboard/guilds/:guildId/economy/titles/:titleId/owners/:userId
  router.on(['POST', 'DELETE'], [`${base}/economy/titles/:titleId/owners`, `${base}/economy/titles/:titleId/owners/:userId`], ...gate, async (c) => {
    const guildId = c.req.param('guildId')!;
    const grantsOwner = c.req.method === 'POST' && !c.req.param('userId');
    const revokesOwner = c.req.method === 'DELETE' && !!c.req.param('userId');
    if (!grantsOwner && !revokesOwner) return send(c, { error: 'Route introuvable' }, 404);
    try {
      const titleId = c.req.param('titleId')!;
      const title = await prisma.rpgTitle.findUnique({ where: { id: titleId } });
      if (!title || (title.guildId !== guildId && !(await prisma.rpgTitle.findFirst({ where: { id: titleId, guildId }, select: { id: true } })))) {
        return send(c, { error: 'Titre introuvable.' }, 404);
      }

      const userId = grantsOwner
        ? (await readBody<{ userId?: string }>(c))?.userId
        : c.req.param('userId');
      if (!userId || !/^\d{17,20}$/.test(userId)) {
        return send(c, { error: 'Membre invalide.' }, 400);
      }
      const profile = await prisma.rpgProfile.findUnique({ where: { guildId_userId: { guildId, userId } }, select: { id: true } });
      if (!profile) {
        return send(c, { error: "Ce membre n'a pas encore de personnage RPG." }, 404);
      }

      if (grantsOwner) {
        const granted = await grantTitle(profile.id, titleId);
        if (!granted) {
          return send(c, { error: 'Ce membre possède déjà ce titre.' }, 409);
        }
      } else {
        await revokeTitle(profile.id, titleId);
      }

      await rpgAudit(c, client, grantsOwner ? 'Attribution titre RPG' : 'Retrait titre RPG', `${title.name} - membre ${userId}`);
      return send(c, { success: true });
    } catch (err) {
      return rpgFailure(c, err, "Erreur lors de l'attribution du titre.", TitleError);
    }
  });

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

