import type { Context, Hono } from 'hono';
import type { Client } from 'discord.js';
import { z } from 'zod';
import { generateLeaderboardImage } from '../../../services/core/imageService.js';
import { refreshAchievementsInBackground } from '../../../services/progression/achievementService.js';
import { generateRankCard } from '../../../services/progression/levelingService.js';
import { runWithGuildContext } from '../../../utils/guildContext.js';

type ReadJson = (c: Context) => Promise<Record<string, unknown>>;

const nombre = z.number().finite();
const langue = z.enum(['fr', 'en']);

const carte = z.object({
  guildId: z.string(),
  userId: z.string(),
  level: nombre,
  xp: nombre,
  rank: nombre,
  locale: langue,
});

const classement = z.object({
  guildId: z.string(),
  members: z.array(z.object({
    name: z.string(),
    score: nombre,
    avatarUrl: z.string().nullable(),
    level: nombre,
  })).max(10),
  type: z.enum(['messages', 'voice', 'mixed', 'xp']),
  periodDays: nombre,
  curve: z.object({ baseXp: nombre, linearXp: nombre, exponent: nombre, maxLevel: nombre }),
  locale: langue,
});

const enPng = (c: Context, png: Buffer) => c.body(new Uint8Array(png), 200, { 'Content-Type': 'image/png' });

/** Les images de `/rank` et de `/leaderboard`, dont les commandes sont passées en Rust. */
export function registerLevelingRoutes(router: Hono, client: Client, readJson: ReadJson): void {
  router.post('/api/internal/leveling/rank-card', async (c) => {
    const lu = carte.safeParse(await readJson(c));
    if (!lu.success) return c.json({ error: 'Image illisible.' }, 400);
    const { guildId, userId, level, xp, rank, locale } = lu.data;
    const guild = client.guilds.cache.get(guildId);
    if (!guild) return c.json({ error: 'Serveur indisponible.' }, 503);
    const member = await guild.members.fetch(userId).catch(() => null);
    if (!member) return c.json({ error: 'Membre introuvable.' }, 404);
    refreshAchievementsInBackground(userId);
    return enPng(c, await runWithGuildContext({ guildId, guildName: guild.name }, () =>
      generateRankCard(member, level, xp, rank, locale)));
  });

  router.post('/api/internal/leveling/leaderboard-image', async (c) => {
    const lu = classement.safeParse(await readJson(c));
    if (!lu.success) return c.json({ error: 'Image illisible.' }, 400);
    const { guildId, members, type, periodDays, curve, locale } = lu.data;
    return enPng(c, await runWithGuildContext({ guildId }, () =>
      generateLeaderboardImage(members, type, periodDays, curve, locale)));
  });
}
