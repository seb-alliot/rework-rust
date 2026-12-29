import { Hono } from 'hono';
import { Client } from 'discord.js';
import { logger } from '../../../utils/logger.js';
import { extractLeaderboardWithLlm, type LlmImportInput } from '../../../services/progression/levelImportLlm.js';
import { getGuildPlan } from '../../../services/system/planService.js';
import { levelImportLlmRateLimiter } from '../../limiters.js';
import { checkRateLimit, getGuildName, pushAudit } from '../../shared.js';

import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';

export function createGeneralistModulesRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const gate = guildRoute(client);

  // Lecture par IA de captures ou de texte d'un classement tiers. Ne fait que
  // rendre des lignes : l'admin les relit avant l'analyse et l'import.
  router.post(`${base}/leveling/import/extract`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      if ((await getGuildPlan(guildId)) === 'FREE') {
        return send(c, { error: 'plan_required', message: "La lecture par IA fait partie de l'offre Plus." }, 402);
      }
      // Chaque lecture coûte un appel au modèle : 20 par heure et par serveur.
      if (!checkRateLimit(levelImportLlmRateLimiter, guildId, 20, 60 * 60_000)) {
        return send(c, { error: 'Trop de lectures par IA pour ce serveur, réessaie dans une heure.' }, 429);
      }
      const body = await readBody<LlmImportInput>(c);
      const rows = await extractLeaderboardWithLlm(body ?? {});
      return send(c, { rows });
    } catch (err) {
      logger.error('LevelingAPI', 'Error during LLM leaderboard extraction:', err);
      return fail(c, err, "Impossible de lire ce classement avec l'IA", 'LevelingAPI');
    }
  });

  // Passe tous les membres en revue : sans ça, activer l'auto-rôle ne produit
  // rien tant qu'un membre ne modifie pas son tag ou son statut.
  router.post(`${base}/announcement/autorole-rescan`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const auditUser = `${user.username ?? 'Utilisateur'} (${user.userId})`;
    try {
      const { rescanGuildAutoRoles } = await import('../../../services/features/serverTagRoleService.js');
      const result = await rescanGuildAutoRoles(client, guildId);
      if (!result) {
        return send(c, { error: 'Aucun auto-rôle d\'identité actif sur ce serveur.' }, 400);
      }

      await pushAudit(guildId, {
        user: auditUser,
        action: 'Rescan des auto-rôles d\'identité',
        context: getGuildName(client, guildId),
        module: 'Announcement',
        eventType: 'Manuel',
        details: `${result.scanned} membre(s) analysé(s), ${result.changed} mise(s) à jour de rôle.`,
        channelId: null,
      });

      return send(c, { ok: true, ...result });
    } catch (err) {
      logger.error('WelcomeGoodbyeAPI', 'Error rescanning auto roles:', err);
      return fail(c, err, 'Erreur lors du rescan des auto-rôles', 'WelcomeGoodbyeAPI');
    }
  });

  return router;
}

