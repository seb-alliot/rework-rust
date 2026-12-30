import type { Context, Hono } from 'hono';
import { z } from 'zod';
import { generateMemberStatsImage, generateServerStatsImage } from '../../../services/core/imageService.js';
import { runWithGuildContext } from '../../../utils/guildContext.js';

type ReadJson = (c: Context) => Promise<Record<string, unknown>>;

const nombre = z.number().finite();
const langue = z.enum(['fr', 'en']);
const ligne = z.object({
  label: z.string(),
  value: z.string(),
  avatarUrl: z.string().optional(),
  progress: nombre.optional(),
});
/** Un podium ou trois lignes : le dessin n'a pas de place pour plus. */
const lignes = z.array(ligne).max(3);
/** La plus longue période fait 90 jours. */
const JOURS_MAX = 100;

const statsServeur = z.object({
  guildId: z.string(),
  guildName: z.string(),
  iconUrl: z.string().nullable(),
  periodDays: nombre,
  stats: z.object({
    totalMessages: nombre,
    totalVoice: nombre,
    newMembers: nombre,
    activeMembers: nombre,
    totalMembers: nombre,
  }),
  dailyMessages: z.array(nombre).max(JOURS_MAX),
  tops: z.object({
    messageMembers: lignes,
    messageChannels: lignes,
    voiceMembers: lignes,
    voiceChannels: lignes,
    emojis: lignes,
  }),
  locale: langue,
});

const statsMembre = z.object({
  guildId: z.string(),
  username: z.string(),
  periodDays: nombre,
  stats: z.object({
    totalMessages: nombre,
    totalVoice: nombre,
    activeDays: nombre,
    peakDayMessages: nombre,
  }),
  daily: z.array(z.object({ date: z.string(), messages: nombre, voice: nombre })).max(JOURS_MAX),
  locale: langue,
});

const enPng = (c: Context, png: Buffer) => c.body(new Uint8Array(png), 200, { 'Content-Type': 'image/png' });

/** Les images de `/serverstats` et de `/stats`, dont les commandes sont passées en Rust. */
export function registerAnalyticsRoutes(router: Hono, readJson: ReadJson): void {
  router.post('/api/internal/analytics/server-stats-image', async (c) => {
    const lu = statsServeur.safeParse(await readJson(c));
    if (!lu.success) return c.json({ error: 'Image illisible.' }, 400);
    const { guildId, guildName, periodDays, stats, dailyMessages, tops, iconUrl, locale } = lu.data;
    // Le nom Kotbo du pied de l'image dépend du serveur en cours.
    return enPng(c, await runWithGuildContext({ guildId, guildName }, () =>
      generateServerStatsImage(guildName, periodDays, stats, dailyMessages, tops, iconUrl, locale)));
  });

  router.post('/api/internal/analytics/member-stats-image', async (c) => {
    const lu = statsMembre.safeParse(await readJson(c));
    if (!lu.success) return c.json({ error: 'Image illisible.' }, 400);
    const { guildId, username, periodDays, stats, daily, locale } = lu.data;
    return enPng(c, await runWithGuildContext({ guildId }, () =>
      generateMemberStatsImage(username, periodDays, stats, daily, locale)));
  });
}
