import { Hono } from 'hono';
import type { Client } from 'discord.js';
import prisma from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';
import { getGuildName, pushAudit, broadcastDashboardStateChange } from '../../shared.js';
import {
  dropClaimRoleMissing,
  hasDropClaimRules,
  normalizeDropClaimRules,
  normalizeDropGlobalSettings,
  type DropClaimRules,
} from '@kotbo/shared';
import { PlanLockedError, setDashboardModuleStatus } from '../../../services/core/moduleActivationService.js';
import { isGuildInOnboarding } from '../../../services/core/onboardingGate.js';

import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';

/** Règles de ramassage en clair, pour le journal d'audit. */
function describeClaimRules(rules: DropClaimRules): string {
  if (!hasDropClaimRules(rules)) return 'aucune';
  return [
    rules.dailyLimit > 0 ? `${rules.dailyLimit} par 24 h` : null,
    rules.minMemberDays > 0 ? `${rules.minMemberDays} j d'ancienneté` : null,
    rules.requiredRoleId ? `rôle ${rules.requiredRoleId}` : null,
  ].filter(Boolean).join(', ');
}

/** Rôles du serveur en cache ; `null` sans cache, la vérification est alors laissée au clic. */
function cachedGuildRoleIds(client: Client, guildId: string): string[] | null {
  const roles = client.guilds.cache.get(guildId)?.roles?.cache;
  return roles && roles.size > 0 ? [...roles.keys()] : null;
}

export function createDropsRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const gate = guildRoute(client);

  router.put(`${base}/drops`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const auditUser = `${user.username} (${user.userId})`;
    try {
      const body = await readBody<{
        dropsEnabled?: boolean;
        dropChannelId?: string | null;
        dropMentionRoleId?: string | null;
        dropMentionJackpotOnly?: boolean;
        dropLifetimeMinutes?: number;
        dropDeleteAfterMinutes?: number;
        dropJackpotEnabled?: boolean;
        dropJackpotChance?: number;
        dropJackpotMultiplier?: number;
        dropClaimRules?: Partial<DropClaimRules>;
      }>(c);

      const current = await prisma.guild.findUnique({
        where: { id: guildId },
        select: {
          dropsEnabled: true,
          dropChannelId: true,
          dropMentionRoleId: true,
          dropMentionJackpotOnly: true,
          dropLifetimeMinutes: true,
          dropDeleteAfterMinutes: true,
          dropJackpotEnabled: true,
          dropJackpotChance: true,
          dropJackpotMultiplier: true,
          dropClaimRules: true,
        },
      });

      if (!current) {
        return send(c, { error: 'Serveur non trouvé en base de données.' }, 404);
      }

      // Les bornes viennent de `@kotbo/shared` : le formulaire et l'API refusent
      // exactement les mêmes valeurs.
      const settings = normalizeDropGlobalSettings({
        dropsEnabled: body?.dropsEnabled ?? current.dropsEnabled,
        dropChannelId: body?.dropChannelId === undefined ? current.dropChannelId : (body.dropChannelId || null),
        dropMentionRoleId: body?.dropMentionRoleId === undefined ? current.dropMentionRoleId : (body.dropMentionRoleId || null),
        dropMentionJackpotOnly: body?.dropMentionJackpotOnly ?? current.dropMentionJackpotOnly,
        dropLifetimeMinutes: body?.dropLifetimeMinutes ?? current.dropLifetimeMinutes,
        dropDeleteAfterMinutes: body?.dropDeleteAfterMinutes ?? current.dropDeleteAfterMinutes,
        dropJackpotEnabled: body?.dropJackpotEnabled ?? current.dropJackpotEnabled,
        dropJackpotChance: body?.dropJackpotChance ?? current.dropJackpotChance,
        dropJackpotMultiplier: body?.dropJackpotMultiplier ?? current.dropJackpotMultiplier,
        // Fusion règle par règle : le volet peut n'en envoyer qu'une.
        dropClaimRules: { ...normalizeDropClaimRules(current.dropClaimRules), ...body?.dropClaimRules },
      });

      // Un rôle requis nouvellement choisi doit exister : sinon plus personne ne
      // ramasse. Un rôle déjà enregistré puis supprimé ne bloque pas le reste des
      // réglages, la page le signale et le clic l'ignore.
      const previousRoleId = normalizeDropClaimRules(current.dropClaimRules).requiredRoleId;
      if (
        settings.dropClaimRules.requiredRoleId !== previousRoleId
        && dropClaimRoleMissing(settings.dropClaimRules, cachedGuildRoleIds(client, guildId))
      ) {
        return send(c, { error: 'Le rôle requis pour ramasser n\'existe pas sur ce serveur.' }, 400);
      }

      // L'interrupteur maître passe par la bascule de module plutôt que par la
      // colonne : elle seule tient la ligne du registre et la colonne au même
      // état, et invalide la garde d'exécution. Uniquement sur un vrai
      // changement, la page renvoyant l'interrupteur à chaque enregistrement.
      if (settings.dropsEnabled !== current.dropsEnabled) {
        const inOnboarding = await isGuildInOnboarding(guildId);
        await setDashboardModuleStatus(guildId, 'drops', settings.dropsEnabled, 'Dashboard', {
          recordIntentWhenLocked: inOnboarding,
        });
      }

      await prisma.guild.update({
        where: { id: guildId },
        data: {
          dropChannelId: settings.dropChannelId,
          dropMentionRoleId: settings.dropMentionRoleId,
          dropMentionJackpotOnly: settings.dropMentionJackpotOnly,
          dropLifetimeMinutes: settings.dropLifetimeMinutes,
          dropDeleteAfterMinutes: settings.dropDeleteAfterMinutes,
          dropJackpotEnabled: settings.dropJackpotEnabled,
          dropJackpotChance: settings.dropJackpotChance,
          dropJackpotMultiplier: settings.dropJackpotMultiplier,
          dropClaimRules: { ...settings.dropClaimRules },
        },
      });

      await pushAudit(guildId, {
        user: auditUser,
        action: 'Mise à jour configuration Drops',
        context: getGuildName(client, guildId),
        module: 'Drops',
        eventType: 'Manuel',
        details: `Drops activés: ${settings.dropsEnabled}, durée de vie: ${settings.dropLifetimeMinutes} min, suppression du message: ${settings.dropDeleteAfterMinutes > 0 ? `${settings.dropDeleteAfterMinutes} min` : 'jamais'}, jackpot: ${settings.dropJackpotEnabled ? `1/${settings.dropJackpotChance} x${settings.dropJackpotMultiplier}` : 'non'}, règles de ramassage: ${describeClaimRules(settings.dropClaimRules)}`,
        channelId: null,
      });

      broadcastDashboardStateChange(guildId, 'drops_updated');
      return send(c, settings);
    } catch (err) {
      if (err instanceof PlanLockedError) {
        return send(c, {
          error: err.message,
          code: 'plan_locked',
          moduleKey: err.moduleKey,
          currentPlan: err.currentPlan,
          requiredPlan: err.requiredPlan,
        }, 402);
      }
      logger.error('DropsAPI', 'Error updating drops config:', err);
      return fail(c, err, 'Erreur lors de la mise à jour de la configuration des drops.', 'DropsAPI');
    }
  });

  return router;
}

