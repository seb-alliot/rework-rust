import { ticketAccessRoleIds } from './ticketRoles.js';
import { RESET_AUTOMATIONS } from './ticketCloseRequestService.js';
import type { Ticket } from '@prisma/client';
import type { ColorResolvable } from 'discord.js';
import {
  ActionRowBuilder,
  ButtonBuilder,
  ButtonStyle,
  ChannelType,
  type Client,
  EmbedBuilder,
  TextChannel,
} from 'discord.js';
import prisma from '../../utils/db.js';
import { COLORS } from '../../utils/embeds.js';
import { broadcastDashboardStateChange } from '../../api/shared/sharding.js';
import { resolveGuildLocale, type PlainMessageKey } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

/**
 * Cycle de vie d'un ticket au-dela de « ouvert / ferme » : rangement en
 * archives, verrou anti-suppression, et remise en service depuis une
 * transcription.
 *
 * Ces trois operations sont declenchees depuis trois surfaces (boutons Discord,
 * commande `/ticket`, API dashboard). Les regrouper ici evite que chacune
 * reimplemente ses propres garde-fous - la limite de restauration, notamment,
 * ne vivait que dans la route dashboard et n'existait donc pas cote Discord.
 */

export type TicketActor = { id: string; username: string };

// ─────────────────────────────────────────────────────────────
// Verrou anti-suppression
// ─────────────────────────────────────────────────────────────

export type DeletionLockState = {
  locked: boolean;
  /** `null` quand le verrou n'a pas d'echeance. */
  until: Date | null;
  reason: string | null;
  byId: string | null;
  byName: string | null;
};

/**
 * Etat reel du verrou, echeance comprise.
 *
 * Un verrou expire est traite comme absent sans attendre qu'une tache de fond
 * le nettoie : la date fait foi, le drapeau n'est qu'un cache.
 */
export function resolveDeletionLock(ticket: Pick<Ticket,
  'deletionLocked' | 'deletionLockedUntil' | 'deletionLockReason' | 'deletionLockedById' | 'deletionLockedByName'
>): DeletionLockState {
  const until = ticket.deletionLockedUntil ? new Date(ticket.deletionLockedUntil) : null;
  const expired = until !== null && until.getTime() <= Date.now();
  return {
    locked: ticket.deletionLocked && !expired,
    until,
    reason: ticket.deletionLockReason ?? null,
    byId: ticket.deletionLockedById ?? null,
    byName: ticket.deletionLockedByName ?? null,
  };
}

/** Durees proposees dans le selecteur de verrou, en millisecondes. */
export const DELETION_LOCK_DURATIONS: { value: string; labelKey: PlainMessageKey; ms: number | null }[] = [
  { value: '7d', labelKey: 'y5_ticketLifecycleService_duration_7d', ms: 7 * 24 * 60 * 60 * 1000 },
  { value: '30d', labelKey: 'y5_ticketLifecycleService_duration_30d', ms: 30 * 24 * 60 * 60 * 1000 },
  { value: '90d', labelKey: 'y5_ticketLifecycleService_duration_90d', ms: 90 * 24 * 60 * 60 * 1000 },
  { value: 'permanent', labelKey: 'y5_ticketLifecycleService_duration_permanent', ms: null },
];

// ─────────────────────────────────────────────────────────────
// Archivage
// ─────────────────────────────────────────────────────────────

function activeChannelName(current: string): string {
  const base = current.replace(/^(ticket|fermé|fermer|archive)-/, '');
  return `fermé-${base}`.slice(0, 100);
}

/**
 * Remet un ticket archive a sa place : categorie d'origine, nom de salon clos et
 * acces du staff retabli. Le ticket repart au statut `CLOSED`, pas `OPEN` : le
 * desarchivage rend le dossier manipulable, la reouverture reste un geste a
 * part.
 */
export async function unarchiveTicket(
  client: Client,
  ticketId: string,
  actor: TicketActor,
): Promise<Ticket> {
  const ticket = await prisma.ticket.findUnique({ where: { id: ticketId } });
  if (!ticket) throw new Error('Ticket introuvable.');
  if (ticket.status !== 'ARCHIVED') throw new Error("Ce ticket n'est pas archive.");

  const guildConfig = await prisma.guild.findUnique({ where: { id: ticket.guildId } });
  if (!guildConfig) throw new Error('Configuration du serveur introuvable.');

  const channelId = ticket.channelId ?? ticket.threadId;
  const channel = channelId ? await client.channels.fetch(channelId).catch(() => null) : null;

  const o = { locale: await resolveGuildLocale(ticket.guildId, client.guilds.cache.get(ticket.guildId)?.preferredLocale) };
  if (channel instanceof TextChannel) {
    const targetCategoryId = ticket.archivedFromCategoryId
      ?? ticket.categoryId
      ?? guildConfig.ticketCategoryId
      ?? null;
    if (targetCategoryId && targetCategoryId !== channel.parentId) {
      const category = await client.channels.fetch(targetCategoryId).catch(() => null);
      if (category && category.type === ChannelType.GuildCategory) {
        await channel.setParent(category.id, { lockPermissions: false, reason: m.y5_ticketLifecycleService_audit_unarchived_by({ user: actor.username }, o) })
          .catch(() => null);
      }
    }

    for (const roleId of ticketAccessRoleIds(guildConfig, ticket).filter((id) => channel.guild.roles.cache.has(id))) {
      await channel.permissionOverwrites.edit(roleId, {
        ViewChannel: true, SendMessages: true, ReadMessageHistory: true, EmbedLinks: true, AttachFiles: true,
      }).catch(() => null);
    }

    await channel.setName(activeChannelName(channel.name), m.y5_ticketLifecycleService_audit_unarchived({}, o)).catch(() => null);

    const embed = new EmbedBuilder()
      .setTitle(m.y5_ticketLifecycleService_unarchived_title({}, o))
      .setDescription(m.y5_ticketLifecycleService_unarchived_desc({ user: actor.id }, o))
      .setColor(COLORS.primary as ColorResolvable)
      .setTimestamp()
      .setFooter({ text: `Kotbo · Ticket ID: ${ticket.id}` });

    const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
      new ButtonBuilder().setCustomId(`ticket:reopen:${ticket.id}`).setLabel(m.y5_ticketLifecycleService_button_reopen({}, o)).setStyle(ButtonStyle.Success).setEmoji('🔓'),
      new ButtonBuilder().setCustomId(`ticket:archive:${ticket.id}`).setLabel(m.y5_ticketLifecycleService_button_archive({}, o)).setStyle(ButtonStyle.Secondary).setEmoji('📦'),
    );

    await channel.send({ embeds: [embed], components: [row], allowedMentions: { parse: [] } }).catch(() => null);
  }

  const updated = await prisma.ticket.update({
    where: { id: ticketId },
    data: {
      status: 'CLOSED',
      archivedById: null,
      ...RESET_AUTOMATIONS,
      archivedByName: null,
      archivedAt: null,
      archivedFromCategoryId: null,
    },
  });
  broadcastDashboardStateChange(updated.guildId, 'tickets_updated');
  return updated;
}
