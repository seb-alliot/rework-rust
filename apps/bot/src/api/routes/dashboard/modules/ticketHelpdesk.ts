/**
 * Routes du centre de support, à côté des routes historiques des tickets :
 *
 *   PATCH /tickets/:id/properties   priorité et étiquettes
 *   POST  /tickets/:id/assign       attribuer à un membre du staff (ou retirer)
 *   GET   /tickets/agents           qui peut recevoir un ticket, et sa charge
 *   GET   /tickets/stats?days=      performance du support
 *   POST  /tickets/:id/approve      valider une demande en attente
 *   POST  /tickets/:id/reject       la refuser, motif facultatif
 *
 * Appelées par `handleTicketsRoutes` une fois le droit d'accès aux tickets
 * vérifié.
 */
import { Hono } from 'hono';
import { type Client } from 'discord.js';
import prisma from '../../../../utils/db.js';
import { getGuildName, pushAudit } from '../../../shared.js';
import { approvePendingTicket, approvalErrorMessage, rejectPendingTicket } from '../../../../services/features/ticketService.js';
import { ticketsGate } from './tickets.js';
import { auditUserOf, readBody, send } from '../../../hono/dashboard/kit.js';

export function createTicketHelpdeskRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  // Même garde que les tickets : le répartiteur d'origine la posait avant ces routes.
  const gate = ticketsGate(client);

  // Mêmes fonctions que les boutons « Valider » et « Refuser » de Discord.
  router.post(`${base}/tickets/:ticketId/:decision{approve|reject}`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const auditUser = auditUserOf(c);
    const ticketId = c.req.param('ticketId');
    const decision = c.req.param('decision');
    const guild = client.guilds.cache.get(guildId);
    const ticket = await prisma.ticket.findFirst({ where: { id: ticketId, guildId } });
    if (!ticket || !guild) {
      return send(c, { error: 'Demande introuvable' }, 404);
    }
    if (ticket.status !== 'PENDING') {
      return send(c, { error: 'Cette demande a déjà été traitée.' }, 409);
    }
    const reviewer = { id: user.userId, username: user.username ?? user.userId };
    try {
      if (decision === 'approve') {
        const guildConfig = await prisma.guild.findUnique({ where: { id: guildId } });
        if (!guildConfig) return send(c, { error: 'Demande introuvable' }, 404);
        const result = await approvePendingTicket(client, guild, guildConfig, ticket, reviewer);
        await pushAudit(guildId, {
          user: auditUser,
          action: 'Demande de ticket validée',
          context: getGuildName(client, guildId),
          module: 'Tickets',
          eventType: 'Manuel',
          details: `Demande de ${ticket.username} validée depuis le dashboard.`,
          channelId: null,
        }).catch(() => null);
        return send(c, { ok: true, message: result.userMessage, ticketId: result.ticketId ?? ticket.id });
      } else {
        const body = await readBody<{ reason?: unknown }>(c);
        const reason = typeof body?.reason === 'string' && body.reason.trim() ? body.reason.trim().slice(0, 500) : null;
        await rejectPendingTicket(client, guild, ticket, reviewer, reason);
        await pushAudit(guildId, {
          user: auditUser,
          action: 'Demande de ticket refusée',
          context: getGuildName(client, guildId),
          module: 'Tickets',
          eventType: 'Manuel',
          details: `Demande de ${ticket.username} refusée depuis le dashboard${reason ? ` : ${reason}` : ''}.`,
          channelId: null,
        }).catch(() => null);
        return send(c, { ok: true });
      }
    } catch (err) {
      // Les messages sont écrits pour Discord : on retire l'émoji de tête.
      return send(c, { error: approvalErrorMessage(err).replace(/^(?:❌|⚠️|\s)+/u, '') }, 409);
    }
  });

  return router;
}

