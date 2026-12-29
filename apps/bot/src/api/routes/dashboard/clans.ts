import { Hono } from 'hono';
import type { Client } from 'discord.js';
import prisma from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';
import { getGuildName, pushAudit, broadcastDashboardStateChange } from '../../shared.js';
import { handleEndSeason, settleRaidBeforeSeasonEnd } from '../../../services/community/clanService.js';
import { fail, guildRoute, send } from '../../hono/dashboard/kit.js';

export function createClansRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const gate = guildRoute(client);

  router.post(`${base}/clans/reset-season`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const auditUser = `${user.username} (${user.userId})`;
    try {
      const guild = await prisma.guild.findUnique({
        where: { id: guildId },
        select: { currentClanSeason: true, clanSeasonStartsAt: true, clanSeasonEndsAt: true },
      });

      if (!guild) {
        return send(c, { error: 'Serveur introuvable.' }, 404);
      }

      const nextSeason = guild.currentClanSeason + 1;

      let nextStartsAt: Date | null = null;
      let nextEndsAt: Date | null = null;

      // Cf. checkAndProgressClanSeasons : une durée nulle ou négative produirait
      // une saison immédiatement expirée, reclôturée par le cron toutes les 15 min.
      if (guild.clanSeasonStartsAt && guild.clanSeasonEndsAt) {
        const durationMs = guild.clanSeasonEndsAt.getTime() - guild.clanSeasonStartsAt.getTime();
        if (durationMs > 0) {
          nextStartsAt = new Date();
          nextEndsAt = new Date(nextStartsAt.getTime() + durationMs);
        }
      }

      // Le raid en cours est soldé avant que le compteur ne change : ses points sont
      // crédités dans la saison lue en base au moment du versement, et la fin de saison
      // part en arrière-plan juste après. Solder plus tard créditerait la saison suivante.
      await settleRaidBeforeSeasonEnd(guildId, client, guild.currentClanSeason);

      // 1. Mettre à jour la saison en base de données immédiatement
      await prisma.guild.update({
        where: { id: guildId },
        data: { 
          currentClanSeason: nextSeason,
          clanSeasonStartsAt: nextStartsAt,
          clanSeasonEndsAt: nextEndsAt,
        },
      });

      // 2. Décerner les bonus, renommer les QG et publier les annonces de fin de saison en arrière-plan
      void handleEndSeason(guildId, client, auditUser, guild.currentClanSeason, nextSeason).catch((err) => {
        logger.error('ClansAPI', 'Error handling end season in background:', err);
      });

      await pushAudit(guildId, {
        user: auditUser,
        action: 'Reset Saison de Clans',
        context: getGuildName(client, guildId),
        module: 'Clans',
        eventType: 'Manuel',
        details: `Saison de clan réinitialisée. Nouvelle saison active: ${nextSeason}`,
        channelId: null,
      });

      broadcastDashboardStateChange(guildId, 'clans_updated');

      return send(c, { currentClanSeason: nextSeason });
    } catch (err) {
      logger.error('ClansAPI', 'Error resetting clan season:', err);
      return fail(c, err, 'Erreur lors de la réinitialisation de la saison.', 'ClansAPI');
    }
  });

  return router;
}

