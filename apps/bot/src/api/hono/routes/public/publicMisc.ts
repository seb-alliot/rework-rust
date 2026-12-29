/**
 * Routes publiques diverses : image de broadcast, métadonnées OAuth du MCP,
 * image d'activité d'un profil, flux RSS et actualités d'un serveur.
 */
import { Hono } from 'hono';
import prisma from '../../../../utils/db.js';
import { logger } from '../../../../utils/logger.js';
import { SNOWFLAKE, fail, send } from './kit.js';

export function createPublicMiscRouter(): Hono {
  const router = new Hono();

  router.get('/api/public/profile/:userId/activity-image', async (c) => {
    const userId = c.req.param('userId');
    if (!SNOWFLAKE.test(userId)) return send(c, { error: 'ID utilisateur invalide' }, 400);
    // Bornée : sans plafond, la fenêtre se règle sur tout l'historique du membre.
    const days = Math.min(Math.max(parseInt(c.req.query('days') || '14', 10) || 14, 1), 90);
    try {
      // Même règle que la route profil : un membre dont tous les profils sont privés n'expose pas son activité.
      const publicProfile = await prisma.memberProfile.findFirst({
        where: { userId, isProfilePrivate: false },
        select: { id: true },
      });
      if (!publicProfile) return send(c, { error: 'Profil introuvable ou privé' }, 404);

      const since = new Date();
      since.setDate(since.getDate() - days + 1);
      const startKey = `${since.getFullYear()}-${String(since.getMonth() + 1).padStart(2, '0')}-${String(since.getDate()).padStart(2, '0')}`;

      const stats = await prisma.memberDailyStat.findMany({
        where: { userId, dateKey: { gte: startKey } },
        orderBy: { dateKey: 'asc' },
        select: { dateKey: true, messagesCount: true, voiceMinutes: true },
      });

      const map: Record<string, { messages: number; voice: number }> = Object.create(null);
      for (const s of stats) {
        if (!map[s.dateKey]) map[s.dateKey] = { messages: 0, voice: 0 };
        map[s.dateKey].messages += s.messagesCount;
        map[s.dateKey].voice += s.voiceMinutes;
      }
      const dailyData = Object.keys(map)
        .sort()
        .map((date) => ({ date, messages: map[date].messages, voice: map[date].voice }));

      const totalMessages = dailyData.reduce((a, b) => a + b.messages, 0);
      const totalVoice = dailyData.reduce((a, b) => a + b.voice, 0);
      const activeDays = dailyData.length;
      const peakDayMessages = dailyData.reduce((a, b) => Math.max(a, b.messages), 0);

      const { generateMemberStatsImage } = await import('../../../../services/core/imageService.js');
      const buffer = await generateMemberStatsImage(userId, days, { totalMessages, totalVoice, activeDays, peakDayMessages }, dailyData);
      return c.body(new Uint8Array(buffer), 200, { 'Content-Type': 'image/png', 'Cache-Control': 'public, max-age=300' });
    } catch (err) {
      logger.error('PublicAPI', `Error generating activity image for ${userId}:`, err);
      return fail(c, err, 'Erreur lors de la génération du graphique', 'PublicAPI');
    }
  });

  return router;
}
