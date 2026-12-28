import { Hono, type Context } from 'hono';
import { Client } from 'discord.js';
import prisma from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';
import {
  fullSyncStaffRoles,
  autoSetupRoleMappings,
  createStaffServerLink,
} from '../../../services/staff/staffServerService.js';

import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';
export function createStaffServerRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const gate = guildRoute(client);

  const helpers = (c: Context) => {
    const guildId = c.req.param('guildId')!;
    return {
      /**
       * Le lien doit relier le serveur ouvert, comme pour sa modification ou sa suppression :
       * les correspondances de rôles et la synchronisation le prenaient par son seul
       * identifiant, et le staff d'un autre serveur pouvait décider des rôles distribués ici.
       */
      ownsLink: async (linkId: string): Promise<boolean> => {
        const link = await prisma.staffServerLink.findUnique({
          where: { id: linkId },
          select: { mainGuildId: true, staffGuildId: true },
        });
        return Boolean(link && (link.mainGuildId === guildId || link.staffGuildId === guildId));
      },
    };
  };

  router.post(`${base}/staff-server`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    try {
      const body = await readBody(c);
      const staffGuildId = typeof body?.staffGuildId === 'string' ? body.staffGuildId : null;
      const syncMode = body?.syncMode;
      if (!staffGuildId || (syncMode !== 'BIDIRECTIONAL' && syncMode !== 'MAIN_TO_STAFF' && syncMode !== 'STAFF_TO_MAIN')) {
        return send(c, { error: 'staffGuildId et syncMode requis' }, 400);
      }

      const optionalId = (value: unknown) => (typeof value === 'string' ? value : undefined);

      const staffGuild = client.guilds.cache.get(staffGuildId);
      if (!staffGuild) {
        return send(c, { error: 'Le bot n\'est pas présent sur le serveur staff.' }, 400);
      }

      const linkResult = await createStaffServerLink({
        mainGuildId: guildId,
        staffGuildId,
        syncMode,
        hierarchyId: optionalId(body?.hierarchyId),
        simpleStaffRoleId: optionalId(body?.simpleStaffRoleId),
        mainLogChannelId: optionalId(body?.mainLogChannelId),
        staffLogChannelId: optionalId(body?.staffLogChannelId),
        createdByUserId: user.userId,
        client,
      });

      if ('error' in linkResult) {
        return send(c, { error: linkResult.error }, 400);
      }

      const link = linkResult;
      const roleSetup = await autoSetupRoleMappings(link, client);
      const syncResult = await fullSyncStaffRoles(link.id, client);

      const updatedLink = await prisma.staffServerLink.findUnique({
        where: { id: link.id },
        include: { roleMappings: true, hierarchy: true },
      });

      return send(c, {
        ...updatedLink,
        autoSetup: roleSetup,
        initialSync: syncResult,
      }, 201);
    } catch (err) {
      logger.error('StaffServerAPI', 'Erreur POST staff-server', err);
      return fail(c, err, 'Erreur serveur', 'StaffServerAPI');
    }
  });

  router.post(`${base}/staff-server/:linkId/sync`, ...gate, async (c) => {
    const { ownsLink } = helpers(c);
    try {
      const linkId = c.req.param('linkId');
      if (!(await ownsLink(linkId))) {
        return send(c, { error: 'Lien introuvable' }, 404);
      }
      const result = await fullSyncStaffRoles(linkId, client);
      return send(c, result);
    } catch (err) {
      logger.error('StaffServerAPI', 'Erreur sync', err);
      return fail(c, err, 'Erreur serveur', 'StaffServerAPI');
    }
  });

  return router;
}

