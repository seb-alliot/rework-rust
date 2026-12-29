import { Hono } from 'hono';
import type { Client } from 'discord.js';
import { logger } from '../../../utils/logger.js';
import { safePushAudit, getGuildName } from '../../shared.js';
import {
  getRaidProtectionConfig,
  enableJoinLock,
  disableJoinLock,
  enableDmLock,
  disableDmLock,
} from '../../../services/moderation/raidProtectionService.js';

import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';
import {
  createShieldPanelChannel,
  createShieldStatusChannel,
  isShieldLevel,
  postShieldPanel,
  setShieldLevel,
} from '../../../services/moderation/shieldService.js';

export function createRaidProtectionRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const gate = guildRoute(client);

  router.on(['POST'], [`${base}/raid-protection/shield`, `${base}/raid-protection/shield/:shieldAction{panel|status}`], ...gate, async (c) => {
    const shieldAction = c.req.param('shieldAction');
    const guildId = c.req.param('guildId')!;
    const user = c.var.dashboardUser;
    const auditUser = `${user.username ?? 'Utilisateur'} (${user.userId})`;
    try {
      const guild = client.guilds.cache.get(guildId);
      if (!guild) {
        return send(c, { error: 'Serveur introuvable' }, 404);
      }
      const body = (await readBody(c)) ?? {};
      if (!shieldAction) {
        const level = Number(body.level);
        if (!isShieldLevel(level)) {
          return send(c, { error: 'Niveau Shield invalide (1 à 5)' }, 400);
        }
        const result = await setShieldLevel(guild, level, user.userId);
        await safePushAudit(guildId, { user: auditUser, action: `Shield ${result.previous} → ${result.level}`, context: getGuildName(client, guildId), module: 'RaidProtection', eventType: 'Manuel', details: result.warnings.join(' | '), channelId: null }, 'RaidProtectionAPI');
        return send(c, { ...result, config: await getRaidProtectionConfig(guildId) });
      }
      if (shieldAction === 'panel') {
        const channelId = body.create === true ? await createShieldPanelChannel(guild) : String(body.channelId ?? '');
        const result = await postShieldPanel(guild, channelId);
        if (!result.ok) {
          return send(c, { error: result.reason }, 400);
        }
        return send(c, { channelId, config: await getRaidProtectionConfig(guildId) });
      }
      if (shieldAction === 'status') {
        const channelId = await createShieldStatusChannel(guild);
        return send(c, { channelId, config: await getRaidProtectionConfig(guildId) });
      }
    } catch (err) {
      logger.error('RaidProtectionAPI', 'Erreur Shield:', err);
      return fail(c, err, 'Erreur Shield', 'RaidProtectionAPI');
    }
  });

  router.post(`${base}/raid-protection/:sub{joinlock|dmlock}`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const auditUser = `${user.username ?? 'Utilisateur'} (${user.userId})`;
    const sub = c.req.param('sub');
    try {
      const body = await readBody<{ active?: boolean; hours?: number }>(c);
      const guild = client.guilds.cache.get(guildId);
      if (!guild) {
        return send(c, { error: 'Serveur introuvable' }, 404);
      }
      const until = body?.hours ? new Date(Date.now() + body.hours * 60 * 60 * 1000) : null;
      if (sub === 'joinlock') {
        if (body?.active) await enableJoinLock(guild, until);
        else await disableJoinLock(guild);
      } else {
        if (body?.active) await enableDmLock(guild, until);
        else await disableDmLock(guild);
      }
      await safePushAudit(guildId, {
        user: auditUser,
        action: `${sub === 'joinlock' ? 'Join lock' : 'DM lock'} ${body?.active ? 'activé' : 'désactivé'}`,
        context: getGuildName(client, guildId),
        module: 'RaidProtection',
        eventType: 'Manuel',
        details: '',
        channelId: null,
      }, 'RaidProtectionAPI');
      return send(c, { config: await getRaidProtectionConfig(guildId) });
    } catch (err) {
      logger.error('RaidProtectionAPI', `Erreur ${sub}:`, err);
      return fail(c, err, 'Erreur lors du changement de verrou', 'RaidProtectionAPI');
    }
  });

  return router;
}

