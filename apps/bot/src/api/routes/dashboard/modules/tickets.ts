/** Routes dashboard du module `tickets`. */
import { registerGithubRoutes } from './ticketGithubRoutes.js';
import { registerTranscriptStorageRoutes } from './ticketTranscriptStorageRoutes.js';
import { Hono } from 'hono';
import { createMiddleware } from 'hono/factory';
import type { Client } from 'discord.js';
import { resolveMemberFeatureAccess, type FeatureAccessMap } from '../../../shared.js';

import { guildRoute, send } from '../../../hono/dashboard/kit.js';

export function ticketsGate(client: Client) {
  const ticketAccess = createMiddleware<{ Variables: { ticketFeatureAccess: FeatureAccessMap } }>(async (c, next) => {
    const access = c.var.effectiveAccess;
    const isStaff = access.level === 'admin' || access.level === 'moderator';
    if (!isStaff) return send(c, { error: 'Accès refusé. Réservé au staff.' }, 403);

    // Masquer la section dans la navigation ne suffit pas : sans ce controle,
    // l'URL et l'API continuent de servir les tickets et leurs transcripts a
    // un staff a qui le role interdit la page.
    const featureAccess = await resolveMemberFeatureAccess(client, c.req.param('guildId')!, access, c.var.dashboardUser.userId);
    if (!featureAccess.tickets?.canView) {
      return send(c, { error: 'Accès refusé. Votre rôle ne donne pas accès aux tickets.' }, 403);
    }
    c.set('ticketFeatureAccess', featureAccess);
    await next();
  });
  return [...guildRoute(client), ticketAccess] as const;
}

export function createTicketsRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const gate = ticketsGate(client);

  registerTranscriptStorageRoutes(router, base, gate, client);
  registerGithubRoutes(router, base, gate, client);

  return router;
}

