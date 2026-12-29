import { Hono } from 'hono';
import { createMiddleware } from 'hono/factory';
import { Client } from 'discord.js';
import prisma from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';
import { UserFacingError } from '../../../utils/userFacingError.js';
import { canManageGiveaways, getGiveawayConfig } from '../../../services/features/giveawayConfigService.js';
import { removeGiveawayParticipant, setGiveawayBlocked } from '../../../services/features/giveawayService.js';
import { resolveMemberAvatarUrl } from '../../../services/moderation/memberIdentityService.js';
import { extractLeaderboardWithLlm, type LlmImportInput } from '../../../services/progression/levelImportLlm.js';
import { getGuildPlan } from '../../../services/system/planService.js';
import { getGuildName, pushAudit } from '../../shared.js';

import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';

async function withMemberIdentity(
  guildId: string,
  client: Client,
  rows: Array<{ userId: string }>,
) {
  const profiles = await prisma.memberProfile.findMany({
    where: { guildId, userId: { in: rows.map((row) => row.userId) } },
  });
  const profileMap = new Map(profiles.map((profile) => [profile.userId, profile]));
  const discordGuild = client.guilds.cache.get(guildId);

  return rows.map((row) => {
    const profile = profileMap.get(row.userId);
    const discordMember = discordGuild?.members.cache.get(row.userId);

    return {
      ...row,
      username: discordMember?.user?.username || profile?.username || null,
      displayName: discordMember?.displayName || profile?.displayName || profile?.globalName || `Utilisateur ${row.userId}`,
      avatarUrl: resolveMemberAvatarUrl(discordMember, 128) || profile?.avatarUrl || null,
    };
  });
}

export function createGeneralistModulesRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const gate = guildRoute(client);

  // Les écritures sont ouvertes aux rôles gestionnaires déclarés dans
  // l'onglet Configuration : la garde serveur les laisse passer, c'est ici
  // qu'on tranche. Le réglage de ces rôles (`/config`) reste réservé aux
  // administrateurs du dashboard.
  const giveawayManagers = createMiddleware(async (c, next) => {
    const isConfig = /\/giveaways\/config(\/|$)/.test(c.req.path);
    if (c.req.method !== 'GET' && !isConfig && !c.var.effectiveAccess.canManageSettings) {
      const guildId = c.req.param('guildId')!;
      const discordGuild = client.guilds.cache.get(guildId) || await client.guilds.fetch(guildId).catch(() => null);
      const member = discordGuild ? await discordGuild.members.fetch(c.var.dashboardUser.userId).catch(() => null) : null;
      if (!(await canManageGiveaways(member, guildId))) {
        return send(c, { error: 'Gestion des giveaways non autorisée.' }, 403);
      }
    }
    await next();
  });
  const giveawayGate = [...gate, giveawayManagers] as const;

  // Lecture par IA de captures ou de texte d'un classement tiers. Ne fait que
  // rendre des lignes : l'admin les relit avant l'analyse et l'import.
  router.post(`${base}/leveling/import/extract`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      if ((await getGuildPlan(guildId)) === 'FREE') {
        return send(c, { error: 'plan_required', message: "La lecture par IA fait partie de l'offre Plus." }, 402);
      }
      const body = await readBody<LlmImportInput>(c);
      const locale = c.req.header('accept-language')?.startsWith('en') ? 'en' : 'fr';
      const rows = await extractLeaderboardWithLlm(guildId, locale, body ?? {});
      return send(c, { rows });
    } catch (err) {
      // Plafond atteint, clé refusée, IA éteinte : un refus attendu, pas une panne.
      if (err instanceof UserFacingError) return send(c, { error: err.message }, 400);
      logger.error('LevelingAPI', 'Error during LLM leaderboard extraction:', err);
      return fail(c, err, "Impossible de lire ce classement avec l'IA", 'LevelingAPI');
    }
  });

  router.get(`${base}/giveaways/:giveawayId/participants`, ...giveawayGate, async (c) => {
    const guildId = c.req.param('guildId');
    const giveawayId = c.req.param('giveawayId');
    try {
      const [giveaway, config] = await Promise.all([
        prisma.giveaway.findFirst({ where: { id: giveawayId, guildId }, select: { participants: true } }),
        getGiveawayConfig(guildId),
      ]);
      if (!giveaway) {
        return send(c, { error: 'Giveaway introuvable sur ce serveur' }, 404);
      }
      const rows = (ids: string[]) => withMemberIdentity(guildId, client, ids.map((userId) => ({ userId })));
      const [participants, blocked] = await Promise.all([rows(giveaway.participants), rows(config.blockedUserIds)]);
      return send(c, { participants, blocked });
    } catch (err) {
      logger.error('GiveawaysAPI', 'Error fetching participants:', err);
      return fail(c, err, 'Erreur lors de la récupération des participants', 'GiveawaysAPI');
    }
  });

  router.delete(`${base}/giveaways/:giveawayId/participants/:userId`, ...giveawayGate, async (c) => {
    const guildId = c.req.param('guildId');
    const giveawayId = c.req.param('giveawayId');
    const userId = c.req.param('userId');
    const user = c.var.dashboardUser;
    try {
      if (!(await removeGiveawayParticipant(client, guildId, giveawayId, userId))) {
        return send(c, { error: 'Ce membre ne participe pas à ce giveaway' }, 404);
      }
      await pushAudit(guildId, {
        user: `${user.username ?? 'Utilisateur'} (${user.userId})`,
        action: 'Participant retiré d\'un giveaway',
        context: getGuildName(client, guildId),
        module: 'Giveaways',
        eventType: 'Manuel',
        details: `Membre ${userId}, giveaway ${giveawayId}`,
        channelId: null,
      });
      return send(c, { success: true });
    } catch (err) {
      logger.error('GiveawaysAPI', 'Error removing participant:', err);
      return fail(c, err, 'Erreur lors du retrait du participant', 'GiveawaysAPI');
    }
  });

  router.on(['PUT', 'DELETE'], `${base}/giveaways/blocked/:userId`, ...giveawayGate, async (c) => {
    const guildId = c.req.param('guildId')!;
    const userId = c.req.param('userId')!;
    const blocked = c.req.method === 'PUT';
    const user = c.var.dashboardUser;
    if (!/^\d{17,20}$/.test(userId)) {
      return send(c, { error: 'Identifiant de membre invalide' }, 400);
    }
    try {
      await setGiveawayBlocked(client, guildId, userId, blocked);
      await pushAudit(guildId, {
        user: `${user.username ?? 'Utilisateur'} (${user.userId})`,
        action: blocked ? 'Membre exclu des giveaways' : 'Membre réintégré aux giveaways',
        context: getGuildName(client, guildId),
        module: 'Giveaways',
        eventType: 'Manuel',
        details: `Membre ${userId}`,
        channelId: null,
      });
      return send(c, { success: true });
    } catch (err) {
      logger.error('GiveawaysAPI', 'Error updating blocked members:', err);
      return fail(c, err, 'Erreur lors de la mise à jour de l\'exclusion', 'GiveawaysAPI');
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

