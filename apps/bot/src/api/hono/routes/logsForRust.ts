import type { Context, Hono } from 'hono';
import type { Client } from 'discord.js';
import { z } from 'zod';
import { renderLogEntityCard } from '../../../services/moderation/logEntityCards.js';
import { runWithGuildContext } from '../../../utils/guildContext.js';
import { isDiscordId } from './afterRustWrite.js';

type ReadJson = (c: Context) => Promise<Record<string, unknown>>;

const identifiant = z.string().refine(isDiscordId);

const fiche = z.object({
  guildId: identifiant,
  kind: z.enum(['role', 'channel', 'emoji']),
  id: z.string(),
  userId: identifiant,
  isModerator: z.boolean(),
  locale: z.enum(['fr', 'en']),
});

/** Les fiches qu'ouvrent les boutons des journaux, passés en Rust ; `embed` est nul si l'élément n'existe plus. */
export function registerLogsRoutes(router: Hono, client: Client, readJson: ReadJson): void {
  router.post('/api/internal/logs/entity-card', async (c) => {
    const lu = fiche.safeParse(await readJson(c));
    if (!lu.success) return c.json({ error: 'Fiche illisible.' }, 400);
    const { guildId, kind, id, userId, isModerator, locale } = lu.data;
    const guild = client.guilds.cache.get(guildId);
    if (!guild) return c.json({ error: 'Serveur indisponible.' }, 503);
    const user = await client.users.fetch(userId);
    const card = await runWithGuildContext({ guildId, guildName: guild.name }, () =>
      renderLogEntityCard({ user, locale, isMod: isModerator }, guild, kind, id));
    return c.json({ embed: card?.toJSON() ?? null });
  });
}
