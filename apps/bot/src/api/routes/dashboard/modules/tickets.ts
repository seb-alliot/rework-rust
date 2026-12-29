/** Routes dashboard du module `tickets`. */
import { slotsFromAvailability } from '../../../../services/features/ticketSupportHours.js';
import { registerGithubRoutes } from './ticketGithubRoutes.js';
import { registerTranscriptStorageRoutes } from './ticketTranscriptStorageRoutes.js';
import { Hono } from 'hono';
import { createMiddleware } from 'hono/factory';
import type { Client } from 'discord.js';
import prisma from '../../../../utils/db.js';
import { errorMessage, errorStack } from '../../../../utils/errors.js';
import { logger } from '../../../../utils/logger.js';
import { broadcastDashboardStateChange, getDashboardUrl, getGuildName, pushAudit, resolveMemberFeatureAccess, type FeatureAccessMap } from '../../../shared.js';

import { auditUserOf, fail, guildRoute, readBody, send } from '../../../hono/dashboard/kit.js';
import { publicErrorMessage } from '../../../../utils/publicError.js';

export function ticketsGate(client: Client) {
  const ticketAccess = createMiddleware<{ Variables: { ticketFeatureAccess: FeatureAccessMap } }>(async (c, next) => {
    const access = c.var.effectiveAccess;
    const isStaff = access.level === 'admin' || access.level === 'moderator';
    if (!isStaff) return send(c, { error: 'Accès refusé. Réservé au staff.' }, 403);

    // Masquer la section dans la navigation ne suffit pas : sans ce controle,
    // l'URL et l'API continuent de servir les tickets et leurs transcripts a
    // un staff a qui le role interdit la page.
    const featureAccess = await resolveMemberFeatureAccess(client, c.req.param('guildId')!, access, c.var.dashboardUser.userId);
    if (!featureAccess.tickets?.canView) {
      return send(c, { error: 'Accès refusé. Votre rôle ne donne pas accès aux tickets.' }, 403);
    }
    c.set('ticketFeatureAccess', featureAccess);
    await next();
  });
  return [...guildRoute(client), ticketAccess] as const;
}

export function createTicketsRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const gate = ticketsGate(client);

  // Proposition seulement : rien n'est enregistré avant que l'administrateur ne sauvegarde.
  router.get(`${base}/tickets/support-hours-auto`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    if (c.var.effectiveAccess.level !== 'admin') {
      return send(c, { error: 'Seuls les administrateurs peuvent modifier la configuration.' }, 403);
    }
    try {
      const [guild, staff, availabilities] = await Promise.all([
        prisma.guild.findUnique({ where: { id: guildId }, select: { timezone: true } }),
        prisma.staffMember.findMany({ where: { guildId }, select: { userId: true } }),
        prisma.staffAvailability.findMany({ where: { guildId }, select: { userId: true, cells: true } }),
      ]);
      // Un ancien membre du staff garde sa ligne de disponibilités : elle ne compte plus.
      const current = new Set(staff.map((s) => s.userId));
      const cells = availabilities.filter((a) => current.has(a.userId)).map((a) => a.cells);
      return send(c, { slots: slotsFromAvailability(cells, String(guild?.timezone ?? '')) });
    } catch (err) {
      logger.error('TicketsAPI', 'Error computing support hours:', err);
      return fail(c, err, 'Erreur configuration', 'TicketsAPI');
    }
  });

  registerTranscriptStorageRoutes(router, base, gate, client);
  registerGithubRoutes(router, base, gate, client);

  // POST /tickets/import/scan|apply : reprise des tickets d'un autre bot.
  router.post(`${base}/tickets/import/:step{scan|apply}`, ...gate, async (c) => {
    const guildId = c.req.param('guildId')!;
    // Le scan lit tous les salons, y compris ceux que le staff ne voit pas.
    if (c.var.effectiveAccess.level !== 'admin') {
      return send(c, { error: 'Accès refusé. L’import est réservé aux administrateurs.' }, 403);
    }
    try {
      const body = (await readBody<{ categoryIds?: unknown; channelIds?: unknown; offset?: unknown; postPanel?: unknown; transcripts?: unknown }>(c)) ?? {};
      const ids = (value: unknown) => (Array.isArray(value) ? value.filter((id): id is string => typeof id === 'string').slice(0, 100) : []);
      const { scanForeignTickets, importForeignTickets } = await import('../../../../services/features/ticketImportService.js');
      if (c.req.param('step') === 'scan') {
        const offset = Math.max(0, Math.trunc(Number(body.offset)) || 0);
        return send(c, await scanForeignTickets(client, guildId, ids(body.categoryIds), offset));
      }

      const result = await importForeignTickets(client, guildId, {
        channelIds: ids(body.channelIds),
        categoryIds: ids(body.categoryIds),
        postPanel: body.postPanel === true,
        transcripts: body.transcripts === true,
      });
      if (result.imported > 0) {
        await pushAudit(guildId, {
          user: auditUserOf(c),
          action: 'Import de tickets',
          context: getGuildName(client, guildId),
          module: 'Tickets',
          eventType: 'Manuel',
          details: `${result.imported} ticket(s) repris d’un autre bot.`,
          channelId: null,
        });
        broadcastDashboardStateChange(guildId, 'tickets_updated');
      }
      return send(c, result);
    } catch (err: unknown) {
      logger.error('TicketsAPI', `Error importing tickets: ${errorStack(err)}`);
      return send(c, { error: `Erreur lors de l’import : ${publicErrorMessage(err)}` }, 500);
    }
  });

  router.post(`${base}/tickets/:ticketId/:archiveAction{archive|unarchive}`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const archiveAction = c.req.param('archiveAction');
      const ticketId = c.req.param('ticketId');
      const archiving = archiveAction === 'archive';
      try {
        const ticket = await prisma.ticket.findFirst({ where: { id: ticketId, guildId } });
        if (!ticket) {
          return send(c, { error: 'Ticket introuvable' }, 404);
        }

        const actor = { id: user.userId, username: user.username || 'Staff' };
        const { archiveTicket, unarchiveTicket } = await import('../../../../services/features/ticketLifecycleService.js');
        const { logTicketEvent } = await import('../../../../services/features/ticketService.js');
        const guildConfig = await prisma.guild.findUnique({ where: { id: guildId } });

        if (archiving) {
          const result = await archiveTicket(client, ticketId, actor);
          if (guildConfig) {
            const link = result.transcriptId
              ? `${getDashboardUrl().replace(/\/$/, '')}/transcripts/${result.transcriptId}`
              : undefined;
            await logTicketEvent(client, guildConfig, 'ARCHIVED', result.ticket, actor, link);
          }
          return send(c, { success: true, ticket: result.ticket, transcriptId: result.transcriptId });
        } else {
          const updated = await unarchiveTicket(client, ticketId, actor);
          if (guildConfig) await logTicketEvent(client, guildConfig, 'UNARCHIVED', updated, actor);
          return send(c, { success: true, ticket: updated });
        }
      } catch (err: unknown) {
        logger.error('TicketsAPI', `Error on ticket ${archiveAction}: ${errorMessage(err)}`);
        return send(c, { error: publicErrorMessage(err) }, 400);
      }
  });

  router.post(`${base}/tickets/:ticketId/:lockAction{lock|unlock}`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const lockAction = c.req.param('lockAction');
      const ticketId = c.req.param('ticketId');
      const locking = lockAction === 'lock';
      try {
        const ticket = await prisma.ticket.findFirst({ where: { id: ticketId, guildId } });
        if (!ticket) {
          return send(c, { error: 'Ticket introuvable' }, 404);
        }

        const actor = { id: user.userId, username: user.username || 'Staff' };
        const { lockTicketDeletion, unlockTicketDeletion } = await import('../../../../services/features/ticketLifecycleService.js');
        const { logTicketEvent } = await import('../../../../services/features/ticketService.js');
        const guildConfig = await prisma.guild.findUnique({ where: { id: guildId } });

        let updated;
        if (locking) {
          const body = await readBody<{ durationMs?: number | null; reason?: string | null }>(c);
          updated = await lockTicketDeletion(ticketId, actor, {
            durationMs: typeof body?.durationMs === 'number' ? body.durationMs : null,
            reason: body?.reason ?? null,
          });
          if (guildConfig) {
            await logTicketEvent(
              client, guildConfig, 'LOCKED', updated, actor,
              updated.deletionLockedUntil ? `<t:${Math.floor(updated.deletionLockedUntil.getTime() / 1000)}:f>` : undefined,
            );
          }
        } else {
          updated = await unlockTicketDeletion(ticketId);
          if (guildConfig) await logTicketEvent(client, guildConfig, 'UNLOCKED', updated, actor);
        }

        return send(c, { success: true, ticket: updated });
      } catch (err: unknown) {
        logger.error('TicketsAPI', `Error on ticket ${lockAction}: ${errorMessage(err)}`);
        return send(c, { error: 'Erreur lors de la mise à jour du verrou' }, 500);
      }
  });

  return router;
}

