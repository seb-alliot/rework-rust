/** Routes dashboard du module `tickets`. */
import { registerGithubRoutes } from './ticketGithubRoutes.js';
import { registerAiKeyRoutes } from './ticketAiKeyRoutes.js';
import { registerTranscriptStorageRoutes } from './ticketTranscriptStorageRoutes.js';
import { UserFacingError } from '../../../../utils/userFacingError.js';
import { listTicketPanelTypes, publishTicketLifecycle } from '../../../../services/features/ticketService.js';
import { Hono, type Context } from 'hono';
import { createMiddleware } from 'hono/factory';
import type { Client } from 'discord.js';
import { randomBytes } from 'node:crypto';
import { cache } from '../../../../utils/cache.js';
import prisma from '../../../../utils/db.js';
import { errorMessage, errorStack } from '../../../../utils/errors.js';
import { resolveGuildLocale } from '../../../../utils/i18n.js';
import { logger } from '../../../../utils/logger.js';
import * as m from '../../../../lib/paraglide/messages.js';
import { broadcastDashboardStateChange, getDashboardUrl, getGuildName, pushAudit, resolveMemberFeatureAccess, type FeatureAccessMap } from '../../../shared.js';
import { type ProvisionedEntry, acquireProvisionLock, missingProvisionPermissions, provisionCooldown, provisionCooldownMessage, releaseProvisionLock, startProvisionCooldown } from '../../../../services/core/channelProvisioningService.js';
import { Prisma } from '@prisma/client';
import { EmbedBuilder, PermissionFlagsBits, TextChannel } from 'discord.js';
import { limitedText } from '../../../../services/features/ticketTypeInput.js';

import { auditUserOf, guildRoute, readBody, send } from '../../../hono/dashboard/kit.js';
import { publicErrorMessage } from '../../../../utils/publicError.js';

/** Profils d'equipe pour repondre aux tickets (« Pole Communication » + avatar). */
const MAX_REPLY_PROFILES = 10;
type ReplyProfile = { id: string; name: string; avatarUrl: string | null };
const replyProfileList = (value: unknown): ReplyProfile[] => (Array.isArray(value) ? value : [])
  .filter((item): item is Record<string, unknown> => !!item && typeof item === 'object')
  .map((item) => ({
    id: typeof item.id === 'string' && /^[\w-]{1,40}$/.test(item.id) ? item.id : randomBytes(6).toString('hex'),
    // Discord refuse « discord » et « clyde » dans un pseudo de webhook : l'envoi retomberait sur le bot.
    name: limitedText(item.name, 80) ?? '',
    avatarUrl: typeof item.avatarUrl === 'string' && /^https:\/\/\S+$/.test(item.avatarUrl.trim()) ? item.avatarUrl.trim().slice(0, 500) : null,
  }))
  .filter((profile) => profile.name)
  .slice(0, MAX_REPLY_PROFILES);

/**
 * Garde des routes Tickets, partagée avec le centre de support : réservé au
 * staff, et à qui le rôle ouvre la section.
 */
/** Discord refuse au-delà de 2 000 caractères ; l'en-tête ajouté en prend une part. */
const TICKET_DASHBOARD_MESSAGE_MAX = 1800;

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

  const helpers = (c: Context) => ({
    // Voir n'est pas effacer : sans ce controle, tout staff a qui la section
    // est ouverte pouvait supprimer une macro ou vider la liste noire.
    canDeleteTickets: () => !!c.var.ticketFeatureAccess.tickets?.canDelete,
  });

  router.delete(`${base}/tickets/transcripts/:transcriptId`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const access = c.var.effectiveAccess;
    if (access.level !== 'admin') {
      return send(c, { error: 'Seuls les administrateurs peuvent supprimer des transcriptions.' }, 403);
    }
    const transcriptId = c.req.param('transcriptId');
    if (!/^[a-zA-Z0-9_-]+$/.test(transcriptId)) {
      return send(c, { error: 'ID de transcription invalide' }, 400);
    }
    try {
      const transcript = await prisma.transcript.findUnique({
        where: { id: transcriptId },
        select: { id: true, guildId: true },
      });
      if (!transcript || transcript.guildId !== guildId) {
        return send(c, { error: 'Transcription introuvable' }, 404);
      }
      await prisma.transcript.delete({ where: { id: transcriptId } });
      return send(c, { ok: true });
    } catch (err: unknown) {
      logger.error('TicketsAPI', `Error deleting transcript: ${(err as Error).message}`);
      return send(c, { error: 'Erreur lors de la suppression de la transcription' }, 500);
    }
  });

  router.post(`${base}/tickets/config/send-embed`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const access = c.var.effectiveAccess;
    if (access.level !== 'admin') {
      return send(c, { error: 'Seuls les administrateurs peuvent envoyer le panel.' }, 403);
    }

    try {
      const { sendTicketSetupEmbed } = await import('../../../../services/features/ticketService.js');
      const body = (await c.req.json().catch(() => null)) as { typeId?: unknown } | null;
      await sendTicketSetupEmbed(client, guildId, typeof body?.typeId === 'string' ? body.typeId : undefined);
      return send(c, { success: true });
    } catch (err: unknown) {
      logger.error('TicketsAPI', `Error sending ticket setup embed: ${errorMessage(err)}`);
      return send(c, { error: publicErrorMessage(err, "Erreur lors de l'envoi de l'embed") }, 500);
    }
  });

  router.post(`${base}/tickets/config/setup`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const access = c.var.effectiveAccess;
    const auditUser = auditUserOf(c);
    if (access.level !== 'admin') {
      return send(c, { error: 'Seuls les administrateurs peuvent mettre le module en route.' }, 403);
    }

    const discordGuild = client.guilds.cache.get(guildId) || await client.guilds.fetch(guildId).catch(() => null);
    if (!discordGuild) {
      return send(c, { error: 'Serveur Discord introuvable.' }, 404);
    }

    const lockKey = `tickets:${guildId}`;
    if (!acquireProvisionLock(lockKey)) {
      return send(c, { error: 'Une mise en route est déjà en cours sur ce serveur.' }, 409);
    }

    const items: ProvisionedEntry[] = [];
    const data: Prisma.GuildUpdateInput = {};
    // Ecrits au fil de l'eau : si une creation echoue en cours de route, la
    // tentative suivante reprend ce qui existe deja au lieu de le dupliquer.
    const persist = async () => {
      if (Object.keys(data).length > 0) {
        await prisma.guild.update({ where: { id: guildId }, data });
      }
    };

    try {
      const cooldown = await provisionCooldown(lockKey);
      if (cooldown) {
        return send(c, { error: provisionCooldownMessage(cooldown, 'La mise en route a déjà été lancée') }, 429);
      }

      const missing = await missingProvisionPermissions(discordGuild, [PermissionFlagsBits.ManageChannels]);
      if (missing.length > 0) {
        return send(c, { error: `Le bot n'a pas les permissions nécessaires : ${missing.join(', ')}.` }, 400);
      }

      // Les salons crees portent le nom dans la langue du serveur : ils sont
      // lus par ses membres, pas par l'admin qui clique depuis le dashboard.
      // Le motif inscrit au journal d'audit Discord la suit pour la meme
      // raison, c'est le serveur qui le relit.
      const locale = await resolveGuildLocale(guildId, discordGuild.preferredLocale);
      const reason = m.setup_reason_tickets({ user: auditUser }, { locale });

      const { provisionTicketChannels } = await import('../../../../services/features/ticketProvisioning.js');
      const outcome = await provisionTicketChannels(discordGuild, { locale, reason, items, data, persist });

      // Sur un salon repris comme sur un salon neuf : l'envoi remplace le
      // panneau de Kotbo deja en place, donc rien a empiler.
      let panelSent = false;
      if (outcome) {
        const { sendTicketSetupEmbed } = await import('../../../../services/features/ticketService.js');
        await sendTicketSetupEmbed(client, guildId);
        panelSent = true;
      }

      // Arme apres l'envoi du panel : un echec a cette etape doit pouvoir
      // etre repris tout de suite, la reprise par identifiant garantissant
      // qu'aucun salon ne sera cree une seconde fois.
      if (items.some(item => item.created)) {
        // Le pseudo seul : l'identifiant Discord alourdit un message d'interface,
        // et le journal d'audit le porte deja pour qui veut remonter la trace.
        await startProvisionCooldown(lockKey, user.username ?? 'Utilisateur');
      }

      await pushAudit(guildId, {
        user: auditUser,
        action: 'Mise en route tickets',
        context: getGuildName(client, guildId),
        module: 'Tickets',
        eventType: 'Manuel',
        details: `Créés : ${items.filter(i => i.created).map(i => i.name).join(', ') || 'aucun'}. Repris : ${items.filter(i => !i.created).map(i => i.name).join(', ') || 'aucun'}.`,
        channelId: outcome.panelChannelId,
      });

      await cache.invalidateGuild(guildId);
      return send(c, { success: true, items, panelSent });
    } catch (err: unknown) {
      await persist().catch(() => null);
      logger.error('TicketsAPI', `Error provisioning ticket module: ${errorMessage(err)}`, errorStack(err));
      return send(c, { error: `Mise en route interrompue : ${publicErrorMessage(err)}`, items }, 500);
    } finally {
      releaseProvisionLock(lockKey);
    }
  });

  registerTranscriptStorageRoutes(router, base, gate, client);
  registerAiKeyRoutes(router, base, gate, client);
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

  router.post(`${base}/tickets/:ticketId/message`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const ticketId = c.req.param('ticketId');
    try {
      const ticket = await prisma.ticket.findFirst({ where: { id: ticketId, guildId } });
      if (!ticket) {
        return send(c, { error: 'Ticket introuvable' }, 404);
      }

      const body = await readBody<{ content: string; profileId?: unknown }>(c);
      if (typeof body?.content !== 'string' || !body.content.trim()) {
        return send(c, { error: 'Contenu du message requis' }, 400);
      }
      if (body.content.length > TICKET_DASHBOARD_MESSAGE_MAX) {
        return send(c, { error: `Message trop long (${TICKET_DASHBOARD_MESSAGE_MAX} caractères maximum).` }, 400);
      }

      // Ticket hors Discord (formulaire web / e-mail) : la réponse est enregistrée en base.
      if (!ticket.channelId) {
        const now = new Date();
        const saved = await prisma.ticketWebMessage.create({
          data: {
            ticketId: ticket.id,
            authorId: user.userId,
            authorName: user.username ?? 'Staff',
            isStaff: true,
            source: 'DASHBOARD',
            content: body.content.trim(),
          },
        });
        await prisma.ticket.update({
          where: { id: ticket.id },
          data: {
            lastStaffMessageAt: now,
            ...(ticket.firstResponseAt ? {} : { firstResponseAt: now, firstResponderId: user.userId }),
          },
        }).catch(() => null);
        return send(c, {
          success: true,
          message: {
            id: saved.id,
            author: {
              id: user.userId,
              username: user.username ?? 'Staff',
              displayName: user.username ?? 'Staff',
              avatar: '',
              bot: false,
            },
            content: saved.content,
            createdAt: saved.createdAt.toISOString(),
          },
        });
      }

      const discordChannel = client.channels.cache.get(ticket.channelId);
      if (!discordChannel || !(discordChannel instanceof TextChannel)) {
        return send(c, { error: 'Salon Discord introuvable' }, 400);
      }

      let profile: ReplyProfile | null = null;
      if (typeof body.profileId === 'string' && body.profileId) {
        const guildRow = await prisma.guild.findUnique({ where: { id: guildId }, select: { ticketReplyProfiles: true } });
        profile = replyProfileList(guildRow?.ticketReplyProfiles).find((p) => p.id === body.profileId) ?? null;
        if (!profile) return send(c, { error: 'Profil de réponse introuvable' }, 400);
      }

      // Comme depuis Discord : signature, envoi au nom du staff (ou du profil
      // d'equipe) par webhook, tour de parole enregistre.
      const staff = await discordChannel.guild.members.fetch(user.userId).catch(() => null);
      const content = body.content.trim();
      if (staff) {
        const { postStaffMessage } = await import('../../../../services/features/ticketService.js');
        const vars = { ticket, staffTag: `<@${staff.id}>`, guildName: discordChannel.guild.name };
        // Aucune mention : le texte vient du dashboard, il ne doit pinguer ni @everyone ni un rôle.
        const messageId = await postStaffMessage({ channel: discordChannel, ticket, staff, content, vars, allowedMentions: { parse: [] }, profile: profile ?? undefined });
        return send(c, {
          success: true,
          message: {
            id: messageId,
            author: {
              id: staff.id,
              username: profile?.name ?? staff.user.username,
              displayName: profile?.name ?? staff.displayName,
              avatar: profile?.avatarUrl ?? staff.displayAvatarURL(),
              bot: false,
            },
            content,
            createdAt: new Date().toISOString(),
          },
        });
      }

      // Hors du serveur (admin global) : pas de membre pour le webhook, le bot poste.
      const sent = await discordChannel.send({
        content: (profile ? content : `**${user.username}** · ${content}`).slice(0, 2000),
        allowedMentions: { parse: [] },
      });
      await prisma.ticket.update({
        where: { id: ticket.id },
        data: { lastStaffMessageAt: sent.createdAt, ...(ticket.firstResponseAt ? {} : { firstResponseAt: sent.createdAt, firstResponderId: user.userId }) },
      }).catch(() => null);

      return send(c, {
        success: true,
        message: {
          id: sent.id,
          author: {
            id: client.user?.id || 'bot',
            username: 'Kotbo',
            displayName: 'Kotbo',
            avatar: client.user?.displayAvatarURL() || '',
            bot: true
          },
          content: sent.content,
          createdAt: sent.createdAt.toISOString()
        }
      });
    } catch (err: unknown) {
      logger.error('TicketsAPI', `Error sending message to ticket: ${errorMessage(err)}`);
      return send(c, { error: "Erreur lors de l'envoi du message" }, 500);
    }
  });

  router.post(`${base}/tickets/:ticketId/claim`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const access = c.var.effectiveAccess;
    const ticketId = c.req.param('ticketId');
    try {
      const ticket = await prisma.ticket.findFirst({ where: { id: ticketId, guildId } });
      if (!ticket) {
        return send(c, { error: 'Ticket introuvable' }, 404);
      }

      const { claimTicket } = await import('../../../../services/features/ticketActionsService.js');
      const updated = await claimTicket(client, ticket, { id: user.userId, username: user.username ?? user.userId }, access.level === 'admin');
      return send(c, updated);
    } catch (err: unknown) {
      if (err instanceof UserFacingError) return send(c, { error: err.message }, 400);
      logger.error('TicketsAPI', `Error claiming ticket: ${errorMessage(err)}`);
      return send(c, { error: 'Erreur lors de la prise en charge du ticket' }, 500);
    }
  });

  // Transfert vers une autre catégorie (un autre type de ticket) : droits du salon, prise en charge et annonce suivent.
  router.post(`${base}/tickets/:ticketId/transfer`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    try {
      const ticket = await prisma.ticket.findFirst({ where: { id: c.req.param('ticketId'), guildId } });
      if (!ticket) return send(c, { error: 'Ticket introuvable' }, 404);
      const body = (await readBody<{ typeId?: unknown; reason?: unknown }>(c)) ?? {};
      const config = await prisma.guild.findUnique({ where: { id: guildId } });
      const target = config ? listTicketPanelTypes(config as unknown as Record<string, unknown>).find((type) => type.id === body.typeId) : undefined;
      if (!target) return send(c, { error: 'Catégorie inconnue' }, 400);

      const { transferTicket } = await import('../../../../services/features/ticketTransferService.js');
      const updated = await transferTicket(client, ticket, target, { id: user.userId, username: user.username ?? user.userId }, typeof body.reason === 'string' ? body.reason : null);
      return send(c, updated);
    } catch (err: unknown) {
      if (err instanceof UserFacingError) return send(c, { error: err.message }, 400);
      logger.error('TicketsAPI', `Error transferring ticket: ${errorMessage(err)}`);
      return send(c, { error: 'Erreur lors du transfert du ticket' }, 500);
    }
  });

  router.post(`${base}/tickets/:ticketId/close`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const ticketId = c.req.param('ticketId');
    try {
      const ticket = await prisma.ticket.findFirst({ where: { id: ticketId, guildId } });
      if (!ticket) {
        return send(c, { error: 'Ticket introuvable' }, 404);
      }

      const { closeTicket } = await import('../../../../services/features/ticketService.js');
      const updated = await closeTicket(client, ticketId, user.userId, user.username ?? user.userId);

      return send(c, updated);
    } catch (err: unknown) {
      logger.error('TicketsAPI', `Error closing ticket: ${errorMessage(err)}`);
      return send(c, { error: 'Erreur' }, 500);
    }
  });

  router.post(`${base}/tickets/:ticketId/reopen`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const ticketId = c.req.param('ticketId');
    try {
      const ticket = await prisma.ticket.findFirst({ where: { id: ticketId, guildId } });
      if (!ticket) {
        return send(c, { error: 'Ticket introuvable' }, 404);
      }

      const { reopenTicket } = await import('../../../../services/features/ticketActionsService.js');
      const updated = await reopenTicket(client, ticket, { id: user.userId, username: user.username ?? user.userId });
      return send(c, updated);
    } catch (err: unknown) {
      if (err instanceof UserFacingError) return send(c, { error: err.message }, 400);
      logger.error('TicketsAPI', `Error reopening ticket: ${errorMessage(err)}`);
      return send(c, { error: 'Erreur' }, 500);
    }
  });

  router.post(`${base}/tickets/:ticketId/restore`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const ticketId = c.req.param('ticketId');
    try {
      const ticket = await prisma.ticket.findFirst({ where: { id: ticketId, guildId } });
      if (!ticket) {
        return send(c, { error: 'Ticket introuvable' }, 404);
      }

      // Quotas et rejeu de la transcription vivent dans le service : le
      // bouton Discord de l'historique membre applique exactement les memes
      // regles, ce que deux implantations paralleles ne garantiraient pas.
      const { checkRestoreEligibility, restoreTicketFromTranscript } = await import('../../../../services/features/ticketLifecycleService.js');
      const { resolveReopenMax } = await import('../../../../services/features/ticketQuotaService.js');
      const quotaConfig = await prisma.guild.findUnique({
        where: { id: guildId },
        select: { ticketQuotaReopenEnabled: true, ticketQuotaReopenMax: true, ticketTypes: true },
      });
      const eligibility = checkRestoreEligibility(
        ticket,
        resolveReopenMax((quotaConfig ?? {}) as Record<string, unknown>, ticket.ticketTypeId),
      );
      if (!eligibility.ok) {
        return send(c, { error: eligibility.error }, 429);
      }

      const result = await restoreTicketFromTranscript(
        client,
        ticketId,
        { id: user.userId, username: user.username || 'Staff' },
        'DASHBOARD',
      );

      return send(c, { success: true, channelId: result.channelId, restoreCount: result.ticket.restoreCount });
    } catch (err: unknown) {
      logger.error('TicketsAPI', `Error restoring ticket: ${errorStack(err)}`);
      return send(c, { error: `Erreur lors de la restauration: ${publicErrorMessage(err)}` }, 500);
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

  router.post(`${base}/tickets/:ticketId/delete`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const ticketId = c.req.param('ticketId');
    try {
      const ticket = await prisma.ticket.findFirst({ where: { id: ticketId, guildId } });
      if (!ticket) {
        return send(c, { error: 'Ticket introuvable' }, 404);
      }

      // Le verrou vaut pour toutes les surfaces : il ne servirait à rien si
      // le dashboard pouvait passer outre ce que Discord refuse.
      const { resolveDeletionLock } = await import('../../../../services/features/ticketLifecycleService.js');
      const lock = resolveDeletionLock(ticket);
      if (lock.locked) {
        return send(c, {
          error: 'Ce ticket est protégé contre la suppression.',
          lockedUntil: lock.until,
          lockReason: lock.reason,
          lockedByName: lock.byName,
        }, 423);
      }

      if (!ticket.channelId) {
        // Web et e-mail n'ont ni salon ni transcription : supprimer, c'est effacer la ligne et ses messages.
        if (ticket.source === 'DISCORD') return send(c, { success: true });
        if (!helpers(c).canDeleteTickets()) {
          return send(c, { error: 'Accès refusé. Votre rôle ne permet pas de supprimer dans les tickets.' }, 403);
        }
        await prisma.ticket.delete({ where: { id: ticket.id } });
        const guildConfig = await prisma.guild.findUnique({ where: { id: guildId } });
        if (guildConfig) {
          const { logTicketEvent } = await import('../../../../services/features/ticketService.js');
          await logTicketEvent(client, guildConfig, 'DELETED', ticket, { id: user.userId, username: user.username || 'Staff' });
        }
        broadcastDashboardStateChange(guildId, 'tickets_updated');
        return send(c, { success: true });
      }

      const ch = client.channels.cache.get(ticket.channelId);
      if (ch && ch instanceof TextChannel) {
        const { generateTranscript } = await import('../../../../services/features/transcriptService.js');
        const { ticketTranscriptFilter, transcriptDmRecipients } = await import('../../../../services/features/ticketTranscriptOptions.js');
        const guildConfig = await prisma.guild.findUnique({ where: { id: guildId } });
        const transcriptData = await generateTranscript(ch, guildConfig ? ticketTranscriptFilter(ticket, guildConfig) : undefined, 'ticket');

        await prisma.ticket.update({
          where: { id: ticketId },
          data: {
            channelId: null,
            status: 'CLOSED',
            transcriptId: transcriptData.id
          }
        });

        const { getDashboardUrl } = await import('../../../shared.js');
        const dashboardUrl = getDashboardUrl();
        const publicLink = `${dashboardUrl}/transcripts/${transcriptData.id}`;
        
        // Sans configuration lisible, on garde le comportement historique : tout le monde est prévenu.
        const usersToDm = guildConfig
          ? transcriptDmRecipients(ticket, guildConfig, user.userId)
          : new Set([ticket.userId, ticket.claimedById, ticket.closedById, user.userId].filter((id): id is string => !!id));

        const serverName = getGuildName(client, guildId);
        const { notifyMany } = await import('../../../../services/notifications/notifyService.js');
        if (usersToDm.size > 0) await notifyMany(usersToDm, {
          guildId,
          kind: 'tickets.update',
          title: 'Transcription de ticket',
          message: `Le ticket d'assistance **${ticket.reason}** du serveur **${serverName}** a été supprimé.\n\nLa transcription complète reste consultable : [Consulter le transcript](${publicLink})`,
          link: publicLink,
        });

        if (guildConfig && guildConfig.ticketLogChannelId) {
          const logCh = client.channels.cache.get(guildConfig.ticketLogChannelId);
          if (logCh && logCh instanceof TextChannel) {
            const logEmbed = new EmbedBuilder()
              .setTitle('🗑️ Ticket Supprimé')
              .setDescription(`Le ticket ouvert par **${ticket.username}** a été définitivement supprimé par **${user.username}** depuis le Dashboard.`)
              .setColor(0x000000)
              .addFields([
                { name: 'Créateur', value: `<@${ticket.userId}>`, inline: true },
                { name: 'Supprimé par', value: `<@${user.userId}>`, inline: true },
                { name: 'Transcription publique', value: `🌐 [Consulter le transcript](${publicLink})` }
              ])
              .setTimestamp()
              .setFooter({ text: `Kotbo · Ticket ID: ${ticket.id}` });
            await logCh.send({ embeds: [logEmbed], allowedMentions: { parse: [] } }).catch(() => {});
          }
        }

        setTimeout(async () => {
          await ch.delete(`Ticket supprimé depuis le Dashboard par ${user.username}`).catch(() => {});
        }, 1000);

        publishTicketLifecycle('DELETED', { ...ticket }, user.userId);
        broadcastDashboardStateChange(guildId, 'tickets_updated');
        return send(c, { success: true, transcriptId: transcriptData.id });
      } else {
        await prisma.ticket.update({
          where: { id: ticketId },
          data: { channelId: null }
        });
        broadcastDashboardStateChange(guildId, 'tickets_updated');
        return send(c, { success: true });
      }
    } catch (err: unknown) {
      logger.error('TicketsAPI', `Error deleting ticket: ${errorMessage(err)}`);
      return send(c, { error: 'Erreur lors de la suppression' }, 500);
    }
  });

  return router;
}

