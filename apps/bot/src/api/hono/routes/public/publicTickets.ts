/**
 * Support & Tickets hors Discord :
 * - Formulaire web public (GET info, POST création)
 * - Suivi public par jeton (GET track, POST reply)
 * - E-mail entrant (POST inbound-email avec secret)
 */
import { canOpenTicketType } from '../../../../services/features/ticketRoles.js';
import { Hono } from 'hono';
import type { Client } from 'discord.js';
import { validateSiteSlug } from '@kotbo/shared';
import prisma from '../../../../utils/db.js';
import * as m from '../../../../lib/paraglide/messages.js';
import { requestLocale } from '../../../shared/requestLocale.js';
import { isOutOfDomainScope } from '../../../../services/system/customDomain.js';
import { rateLimit } from '../../middleware/rateLimit.js';

const SNOWFLAKE_RE = /^\d{17,20}$/;

const trackLimiter = new Map<string, number[]>();

// Formulaire anonyme : ni les types retirés du web, ni ceux réservés à des rôles.
function openOnWeb(guild: object, type: { id?: string; webEnabled?: boolean }): boolean {
  return type.webEnabled !== false && canOpenTicketType(guild, type.id ?? null, []);
}

export function createPublicTicketsRouter(client: Client) {
  const router = new Hono();

  // Info publique du formulaire support d'un serveur, désigné par son identifiant ou son lien personnalisé
  router.get('/api/public/tickets/:guildId/info', async (c) => {
    const ref = c.req.param('guildId').toLowerCase();
    const byId = SNOWFLAKE_RE.test(ref);
    if (!byId && validateSiteSlug(ref) !== null) {
      return c.json({ error: 'Serveur invalide' }, 400);
    }

    const guild = await prisma.guild.findUnique({
      where: byId ? { id: ref } : { ticketWebSlug: ref },
      select: {
        id: true,
        ticketWebFormEnabled: true,
        ticketTypes: true,
        ticketEmbedTitle: true,
        ticketEmbedDesc: true,
      },
    });
    // Le filtre du domaine perso ne voit que les identifiants : un slug se vérifie ici.
    if (!guild || isOutOfDomainScope(guild.id)) {
      return c.json({ error: 'Serveur introuvable' }, 404);
    }

    const discordGuild = client.guilds.cache.get(guild.id);
    const types = Array.isArray(guild.ticketTypes)
      ? (guild.ticketTypes as Array<{ id?: string; label?: string; name?: string; description?: string; emoji?: string; webEnabled?: boolean }>)
        .filter((t) => openOnWeb(guild, t))
        .map((t) => ({
          id: t.id ?? '',
          name: t.label ?? t.name ?? 'Support',
          description: t.description ?? '',
          emoji: t.emoji ?? '',
        }))
      : [];

    return c.json({
      guildId: guild.id,
      guildName: discordGuild?.name ?? m.x2_ih_verif_server_fallback({}, { locale: requestLocale(c) }),
      iconUrl: discordGuild?.iconURL({ size: 128, extension: 'png' }) ?? null,
      enabled: guild.ticketWebFormEnabled,
      // Le titre du panneau Discord s'affiche en texte nu ; la description est rendue par le dashboard.
      title: (guild.ticketEmbedTitle ?? '').replace(/<a?:\w+:\d+>|^#{1,3}\s+|\*|__|~~|`/g, '').trim() || m.y3_ticket_open_ticket({}, { locale: requestLocale(c) }),
      description: guild.ticketEmbedDesc || '',
      ticketTypes: types,
    });
  });

  // Consultation publique d'un ticket via son jeton de suivi
  router.get('/api/public/tickets/track/:token', rateLimit(trackLimiter, 60, 5 * 60 * 1000), async (c) => {
    const token = c.req.param('token');
    if (!token || token.length < 12) {
      return c.json({ error: 'Jeton invalide' }, 400);
    }

    const ticket = await prisma.ticket.findUnique({
      where: { webAccessToken: token },
      include: {
        webMessages: { orderBy: { createdAt: 'asc' } },
      },
    });
    if (!ticket) {
      return c.json({ error: 'Ticket introuvable' }, 404);
    }

    const discordGuild = client.guilds.cache.get(ticket.guildId);
    return c.json({
      ticket: {
        id: ticket.id,
        guildId: ticket.guildId,
        guildName: discordGuild?.name ?? m.x2_ih_verif_server_fallback({}, { locale: requestLocale(c) }),
        username: ticket.username,
        reason: ticket.reason,
        description: ticket.description,
        status: ticket.status,
        source: ticket.source,
        createdAt: ticket.createdAt.toISOString(),
        closedAt: ticket.closedAt?.toISOString() ?? null,
        messages: ticket.webMessages.map((m) => ({
          id: m.id,
          authorName: m.authorName,
          isStaff: m.isStaff,
          source: m.source,
          content: m.content,
          createdAt: m.createdAt.toISOString(),
        })),
      },
    });
  });

  return router;
}
