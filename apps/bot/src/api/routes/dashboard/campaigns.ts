/** Routes dashboard des campagnes marketing. */
import { Hono } from 'hono';
import { createMiddleware } from 'hono/factory';
import type { Client } from 'discord.js';
import { logger } from '../../../utils/logger.js';
import { resolveAudience } from '../../../services/features/campaignService.js';

import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';

function positiveOrNull(value: unknown): number | null {
  const parsed = Number(value);
  if (value === null || value === undefined || value === '' || !Number.isFinite(parsed)) return null;
  return Math.max(0, Math.floor(parsed));
}

function ids(value: unknown): string[] {
  return Array.isArray(value)
    ? value.filter((v): v is string => typeof v === 'string' && v.trim().length > 0).slice(0, 50)
    : [];
}

export function createCampaignsRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const adminAccess = createMiddleware(async (c, next) => {
    if (!c.var.access.canManageSettings) return send(c, { error: 'Accès refusé' }, 403);
    await next();
  });
  const gate = [...guildRoute(client), adminAccess] as const;

  //
  // Compte l'audience avant l'enregistrement : un ciblage qui ne retient
  // personne, ou tout le serveur, se voit mieux avant l'envoi qu'apres.
  router.post(`${base}/campaigns/audience-preview`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const guild = client.guilds.cache.get(guildId) ?? (await client.guilds.fetch(guildId).catch(() => null));
      if (!guild) {
        return send(c, { error: 'Serveur Discord introuvable' }, 404);
      }

      const body = (await readBody<Record<string, unknown>>(c)) ?? {};
      const audience = await resolveAudience(guild, {
        audienceRoleIds: ids(body.audienceRoleIds),
        audienceExcludeRoleIds: ids(body.audienceExcludeRoleIds),
        audienceMinLevel: positiveOrNull(body.audienceMinLevel),
        audienceMinTenureDays: positiveOrNull(body.audienceMinTenureDays),
        audienceInactiveDays: positiveOrNull(body.audienceInactiveDays),
      });

      return send(c, {
        count: audience.length,
        sample: audience.slice(0, 8).map((member) => ({ id: member.id, name: member.user.username })),
      });
    } catch (err) {
      logger.error('CampaignsAPI', 'Erreur audience-preview:', err);
      return fail(c, err, 'Erreur lors du calcul de l\'audience', 'CampaignsAPI');
    }
  });

  return router;
}

