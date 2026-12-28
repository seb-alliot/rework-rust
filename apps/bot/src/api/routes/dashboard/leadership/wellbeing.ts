/**
 * Cellule de suivi : espace confidentiel cloisonné avec accès d'urgence
 * journalisé pour la direction en cas d'enquête interne.
 *
 * Les textes des dossiers sont chiffrés en base (wellbeingCrypto), chaque
 * modification laisse une entrée d'historique, et l'accès d'urgence peut
 * exiger la validation d'une seconde personne et se limiter à un membre.
 *
 * Ce fichier porte la cellule elle-même (état, réglages, revue des accès,
 * désactivation, journal) et monte les routes des dossiers, de l'accès
 * d'urgence, de la charge et des liens avec les membres.
 */
import { Hono } from 'hono';
import type { Client } from 'discord.js';
import prisma from '../../../../utils/db.js';
import { logger } from '../../../../utils/logger.js';
import { fail, guildRoute, readBody, send } from '../../../hono/dashboard/kit.js';
import { MAX_ALERT_USERS, cleanAlertEvents } from '../../../../services/staff/wellbeingAlertPolicy.js';
import {
  emptiesComposition,
  describeConfigChange,
} from '../../../../services/staff/wellbeingAccessPolicy.js';
import { MAX_FOLLOW_UP_DAYS } from '../../../../services/staff/wellbeingCasePolicy.js';
import { sendWellbeingAlert } from '../../../../services/staff/wellbeingAlerts.js';
import { cancelDissolution, requestDissolution } from '../../../../services/staff/wellbeingDissolution.js';
import { bodyText } from '../../../../utils/bodyText.js';
import { cleanProfileRetention } from '../../../../services/staff/wellbeingProfilePolicy.js';
import { applyProfileRetention } from '../../../../services/staff/wellbeingProfiles.js';
import { actorName, audit, resolveWellbeingRole, SNOWFLAKE_RE } from './wellbeingShared.js';
import { createWellbeingBreakGlassRouter } from './wellbeingBreakGlass.js';
import { createWellbeingCasesRouter } from './wellbeingCases.js';
import { createWellbeingCaseItemsRouter } from './wellbeingCaseItems.js';
import { createWellbeingWorkloadRouter } from './wellbeingWorkload.js';
import { createWellbeingCareRouter } from './wellbeingCare.js';

const MAX_STALE_DAYS = 90;

export function createWellbeingRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId/wellbeing';
  const gate = guildRoute(client);
  router.route('/', createWellbeingBreakGlassRouter(client));
  router.route('/', createWellbeingCasesRouter(client));
  router.route('/', createWellbeingCaseItemsRouter(client));
  router.route('/', createWellbeingWorkloadRouter(client));
  router.route('/', createWellbeingCareRouter(client));

  router.put(`${base}/config`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    try {
      const state = await resolveWellbeingRole(client, guildId, user.userId);
      if (!state.canConfigure) {
        return send(c, { error: 'Seul le propriétaire du serveur peut modifier la cellule de suivi.' }, 403);
      }
      const body = await readBody<{
        enabled?: boolean;
        teamRoleIds?: string[];
        teamUserIds?: string[];
        directorRoleIds?: string[];
        directorUserIds?: string[];
        requireReason?: boolean;
        alertChannelId?: string | null;
        alertUserIds?: string[];
        alertEvents?: string[];
        breakGlassApproval?: boolean;
        reportEnabled?: boolean;
        staleCriticalDays?: number;
        backupUserId?: string | null;
        crisisProtocol?: boolean;
        followUpDays?: number;
        sanctionSignal?: boolean;
        distressWatch?: boolean;
        networkPool?: boolean;
        profileRetentionMonths?: number;
      }>(c);
      const cleanIds = (arr: unknown) =>
        Array.isArray(arr) ? arr.filter((x): x is string => typeof x === 'string' && SNOWFLAKE_RE.test(x)) : [];
      // Un salon d'alerte doit appartenir au serveur : sinon les alertes partiraient ailleurs.
      const alertChannelId = (() => {
        const id = bodyText(body?.alertChannelId, 20);
        return SNOWFLAKE_RE.test(id) && state.discordGuild?.channels.cache.has(id) ? id : null;
      })();
      const alertUserIds = [...new Set(cleanIds(body?.alertUserIds))].slice(0, MAX_ALERT_USERS);
      const alertEvents = cleanAlertEvents(body?.alertEvents);
      const staleCriticalDays = typeof body?.staleCriticalDays === 'number' && Number.isInteger(body.staleCriticalDays)
        ? Math.min(Math.max(body.staleCriticalDays, 0), MAX_STALE_DAYS)
        : undefined;
      const followUpDays = typeof body?.followUpDays === 'number' && Number.isInteger(body.followUpDays)
        ? Math.min(Math.max(body.followUpDays, 0), MAX_FOLLOW_UP_DAYS)
        : undefined;
      const profileRetentionMonths = cleanProfileRetention(body?.profileRetentionMonths);
      const toggles = {
        ...(typeof body?.crisisProtocol === 'boolean' ? { crisisProtocol: body.crisisProtocol } : {}),
        ...(typeof body?.sanctionSignal === 'boolean' ? { sanctionSignal: body.sanctionSignal } : {}),
        ...(typeof body?.distressWatch === 'boolean' ? { distressWatch: body.distressWatch } : {}),
        ...(typeof body?.networkPool === 'boolean' ? { networkPool: body.networkPool } : {}),
        ...(profileRetentionMonths !== undefined ? { profileRetentionMonths } : {}),
        ...(followUpDays !== undefined ? { followUpDays } : {}),
      };
      // Le suppléant est un membre désigné de la cellule ; il perd ce rôle s'il en sort.
      const teamUserIdsAfter = body?.teamUserIds !== undefined ? cleanIds(body.teamUserIds) : (state.config?.teamUserIds ?? []);
      const requestedBackup = body?.backupUserId === undefined ? state.config?.backupUserId ?? null : bodyText(body.backupUserId, 20);
      const backupUserId = requestedBackup && teamUserIdsAfter.includes(requestedBackup) ? requestedBackup : null;

      // Désactiver ou vider une cellule active ne se fait pas d'un clic : la
      // désactivation est différée de 24 h et annoncée ; vider la composition
      // est refusé, puisque c'est une désactivation qui ne dirait pas son nom.
      const active = state.config?.enabled === true;
      const teamRoleIdsAfter = body?.teamRoleIds !== undefined ? cleanIds(body.teamRoleIds) : (state.config?.teamRoleIds ?? []);
      if (active && state.config && !emptiesComposition(state.config) && emptiesComposition({ teamUserIds: teamUserIdsAfter, teamRoleIds: teamRoleIdsAfter })) {
        return send(c, { error: 'Pour vider la cellule, désactivez-la : la désactivation prend effet après 24 heures.' }, 400);
      }
      const disabling = active && body?.enabled === false;

      const config = await prisma.wellbeingConfig.upsert({
        where: { guildId },
        create: {
          guildId,
          enabled: body?.enabled === true,
          teamRoleIds: cleanIds(body?.teamRoleIds),
          teamUserIds: cleanIds(body?.teamUserIds),
          directorRoleIds: cleanIds(body?.directorRoleIds),
          directorUserIds: cleanIds(body?.directorUserIds),
          requireReason: body?.requireReason !== false,
          alertChannelId,
          alertUserIds,
          ...(body?.alertEvents !== undefined ? { alertEvents } : {}),
          breakGlassApproval: body?.breakGlassApproval === true,
          reportEnabled: body?.reportEnabled === true,
          ...(staleCriticalDays !== undefined ? { staleCriticalDays } : {}),
          backupUserId,
          ...toggles,
        },
        update: {
          ...(typeof body?.enabled === 'boolean' && !disabling ? { enabled: body.enabled } : {}),
          ...(typeof body?.requireReason === 'boolean' ? { requireReason: body.requireReason } : {}),
          ...(typeof body?.breakGlassApproval === 'boolean' ? { breakGlassApproval: body.breakGlassApproval } : {}),
          ...(typeof body?.reportEnabled === 'boolean' ? { reportEnabled: body.reportEnabled } : {}),
          ...(body?.teamRoleIds !== undefined ? { teamRoleIds: cleanIds(body.teamRoleIds) } : {}),
          ...(body?.teamUserIds !== undefined ? { teamUserIds: cleanIds(body.teamUserIds) } : {}),
          ...(body?.directorRoleIds !== undefined ? { directorRoleIds: cleanIds(body.directorRoleIds) } : {}),
          ...(body?.directorUserIds !== undefined ? { directorUserIds: cleanIds(body.directorUserIds) } : {}),
          ...(body?.alertChannelId !== undefined ? { alertChannelId } : {}),
          ...(body?.alertUserIds !== undefined ? { alertUserIds } : {}),
          ...(body?.alertEvents !== undefined ? { alertEvents } : {}),
          ...(staleCriticalDays !== undefined ? { staleCriticalDays } : {}),
          backupUserId,
          ...toggles,
        },
      });

      // Une durée baissée vaut aussi pour les notes déjà écrites ; une hausse ne rallonge rien.
      if (state.config && config.profileRetentionMonths < state.config.profileRetentionMonths) {
        const shortened = await applyProfileRetention(guildId, config.profileRetentionMonths);
        if (shortened > 0) {
          await audit(client, c, guildId, 'Configuration Cellule de suivi',
            `${shortened} note(s) de fiche ramenée(s) à ${config.profileRetentionMonths} mois.`, 'Sécurité');
        }
      }

      await audit(client, c, guildId, 'Configuration Cellule de suivi', describeConfigChange(state.config, config, (id) => {
        const role = state.discordGuild?.roles.cache.get(id);
        if (role) return `@${role.name}`;
        return state.discordGuild?.members.cache.get(id)?.user.username ?? id;
      }));

      // Les destinataires d'avant comme ceux d'après apprennent le changement :
      // retirer quelqu'un des alertes ne doit pas passer sous silence.
      void sendWellbeingAlert(client, guildId, {
        ...config,
        alertChannelId: config.alertChannelId ?? state.config?.alertChannelId ?? null,
        alertUserIds: [...new Set([...(state.config?.alertUserIds ?? []), ...config.alertUserIds])],
        alertEvents: [...new Set([...(state.config?.alertEvents ?? []), ...config.alertEvents])],
      }, 'CONFIG_CHANGE', { actorId: user.userId });

      const dissolutionAt = disabling
        ? await requestDissolution(client, guildId, { id: user.userId, name: actorName(c) }, 'CONFIG')
        : config.dissolutionAt;
      if (disabling && dissolutionAt) {
        await audit(client, c, guildId, 'Configuration Cellule de suivi',
          `Désactivation de la cellule demandée, effective le ${dissolutionAt.toISOString()} sauf annulation.`, 'Sécurité');
      }

      const { resources: _resources, ...saved } = config;
      return send(c, { config: { ...saved, dissolutionAt } });
    } catch (err) {
      logger.error('WellbeingAPI', 'Error saving config:', err);
      return fail(c, err, 'Erreur lors de la sauvegarde de la configuration.', 'WellbeingAPI');
    }
  });

  // Annuler une désactivation demandée : le propriétaire seul.
  router.post(`${base}/dissolution/cancel`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    try {
      const state = await resolveWellbeingRole(client, guildId, user.userId);
      if (!state.canConfigure) return send(c, { error: 'Seul le propriétaire du serveur peut annuler la désactivation.' }, 403);
      if (!(await cancelDissolution(client, guildId, { id: user.userId }))) {
        return send(c, { error: 'Aucune désactivation en attente.' }, 409);
      }
      await audit(client, c, guildId, 'Configuration Cellule de suivi', 'Désactivation de la cellule annulée.', 'Sécurité');
      return send(c, { ok: true });
    } catch (err) {
      logger.error('WellbeingAPI', 'Error cancelling dissolution:', err);
      return fail(c, err, "Erreur lors de l'annulation.", 'WellbeingAPI');
    }
  });

  return router;
}
