/**
 * Routes dashboard des emojis et stickers interdits.
 *
 *   GET    /emoji-bans                         règles du serveur
 *   POST   /emoji-bans                         crée ou remplace une règle (une sanction par élément)
 *   DELETE /emoji-bans/:id                     suppression
 *   GET    /emoji-bans/search?q=               serveurs recensés par Kotbo (pour interdire tout un serveur)
 *   GET    /emoji-bans/sources/:sourceId       emojis et stickers d'un serveur où Kotbo est présent
 */
import { Hono } from 'hono';
import type { Client } from 'discord.js';
import prisma from '../../../../utils/db.js';
import { fail, guildRoute, send } from '../../../hono/dashboard/kit.js';
import { guildIconUrl } from '../../../../services/core/serverTagService.js';
import {
  customEmojiUrl,
  isPublicGuildRecord,
  publicGuildRecordWhere,
} from '../../../../services/moderation/emojiBanService.js';

const SNOWFLAKE = /^\d{17,20}$/;

export function createEmojiBansRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId/emoji-bans';
  const gate = guildRoute(client);

  router.onError((err, c) => fail(c, err, 'Erreur des emojis interdits', 'EmojiBansAPI'));

  router.get(`${base}/search`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const q = (c.req.query('q') ?? '').trim().slice(0, 100);
    if (!q) return send(c, { servers: [] });
    const rows = await prisma.discordExternalGuild.findMany({
      where: {
        guildId: { not: guildId },
        OR: [{ name: { contains: q, mode: 'insensitive' } }, ...(SNOWFLAKE.test(q) ? [{ guildId: q }] : [])],
        // Filtré en base, avant `take` : des fiches privées mieux classées videraient sinon la page.
        AND: publicGuildRecordWhere(client),
      },
      select: { guildId: true, name: true, icon: true, memberCount: true },
      orderBy: { memberCount: { sort: 'desc', nulls: 'last' } },
      take: 20,
    });
    return send(c, {
      servers: rows.map((r) => ({
        guildId: r.guildId,
        name: r.name,
        iconUrl: guildIconUrl(r.guildId, r.icon),
        memberCount: r.memberCount,
        kotboPresent: client.guilds.cache.has(r.guildId),
      })),
    });
  });

  router.get(`${base}/sources/:sourceId`, ...gate, async (c) => {
    const sourceId = c.req.param('sourceId');
    const row = SNOWFLAKE.test(sourceId)
      ? await prisma.discordExternalGuild.findUnique({ where: { guildId: sourceId }, select: { guildId: true, source: true } })
      : null;
    const source = row && isPublicGuildRecord(client, row) ? client.guilds.cache.get(sourceId) : undefined;
    if (!source) return send(c, { emojis: [], stickers: [], kotboPresent: false });
    const stickers = await source.stickers.fetch().catch(() => source.stickers.cache);
    return send(c, {
      kotboPresent: true,
      emojis: source.emojis.cache.map((e) => ({ id: e.id, name: e.name, animated: Boolean(e.animated), url: customEmojiUrl(e.id, Boolean(e.animated)) })),
      stickers: stickers.map((s) => ({ id: s.id, name: s.name, url: s.url })),
    });
  });

  return router;
}
