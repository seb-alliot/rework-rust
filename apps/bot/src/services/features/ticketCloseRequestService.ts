/**
 * Demande de fermeture, pause des automatisations et note interne d'un ticket.
 *
 * - `/ticket close-request` : le staff demande à l'auteur de confirmer que
 *   c'est réglé. Deux boutons, et une fermeture d'office optionnelle si
 *   l'auteur ne répond pas. Un message de l'auteur annule la demande
 *   (`recordTicketTurn`).
 * - `/ticket pause` : suspend relance d'inactivité, rappel au staff et
 *   fermeture d'office, pour un délai ou sans échéance.
 */
import { ActionRowBuilder, ButtonBuilder, ButtonStyle, type Client } from 'discord.js';
import type { Ticket } from '@prisma/client';
import prisma from '../../utils/db.js';
import { UserFacingError } from '../../utils/userFacingError.js';
import { ticketGuildChannelId } from './ticketGuildChannel.js';
import { resolveGuildLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

async function guildLocale(client: Client, guildId: string) {
  return resolveGuildLocale(guildId, client.guilds.cache.get(guildId)?.preferredLocale ?? null);
}

export const CLOSE_REQUEST_MIN_HOURS = 1;
export const CLOSE_REQUEST_MAX_HOURS = 168;

/** `null` = sans échéance. */
export const PAUSE_DURATIONS: Record<string, number | null> = {
  '1h': 3_600_000,
  '6h': 6 * 3_600_000,
  '12h': 12 * 3_600_000,
  '1d': 24 * 3_600_000,
  '3d': 3 * 24 * 3_600_000,
  '1w': 7 * 24 * 3_600_000,
  '30d': 30 * 24 * 3_600_000,
  indefinite: null,
};

export function clampCloseRequestHours(value: unknown): number | null {
  const n = Number(value);
  if (!Number.isFinite(n) || n <= 0) return null;
  return Math.min(CLOSE_REQUEST_MAX_HOURS, Math.max(CLOSE_REQUEST_MIN_HOURS, Math.floor(n)));
}

export async function requestTicketClose(
  client: Client,
  ticket: Ticket,
  actor: { id: string; username: string },
  options: { reason?: string | null; autoHours?: number | null },
): Promise<void> {
  if (ticket.status !== 'OPEN' && ticket.status !== 'CLAIMED') {
    throw new UserFacingError(m.tkr_err_not_open({}, { locale: await guildLocale(client, ticket.guildId) }));
  }
  const locale = await guildLocale(client, ticket.guildId);
  const channelId = ticketGuildChannelId(ticket);
  const channel = channelId ? await client.channels.fetch(channelId).catch(() => null) : null;
  if (!channel?.isSendable()) throw new UserFacingError(m.tkr_err_no_channel({}, { locale }));

  const autoHours = clampCloseRequestHours(options.autoHours);
  const reason = options.reason?.trim().slice(0, 400) || null;
  const lines = [
    m.tkr_prompt({ opener: `<@${ticket.userId}>`, actor: `<@${actor.id}>` }, { locale }),
    ...(reason ? [`> ${reason}`] : []),
    ...(autoHours ? [m.tkr_prompt_auto({ hours: autoHours }, { locale })] : []),
  ];
  const message = await channel.send({
    content: lines.join('\n'),
    allowedMentions: { users: [ticket.userId] },
    components: [
      new ActionRowBuilder<ButtonBuilder>().addComponents(
        new ButtonBuilder().setCustomId(`ticket:closereq_accept:${ticket.id}`).setLabel(m.tkr_accept_label({}, { locale })).setStyle(ButtonStyle.Success),
        new ButtonBuilder().setCustomId(`ticket:closereq_keep:${ticket.id}`).setLabel(m.tkr_keep_label({}, { locale })).setStyle(ButtonStyle.Secondary),
      ),
    ],
  });

  await prisma.ticket.update({
    where: { id: ticket.id },
    data: {
      closeRequestedAt: new Date(),
      closeRequestedById: actor.id,
      closeRequestReason: reason,
      closeRequestAutoHours: autoHours,
      closeRequestMessageId: message.id,
    },
  });
}

const CLEAR_CLOSE_REQUEST = {
  closeRequestedAt: null,
  closeRequestedById: null,
  closeRequestReason: null,
  closeRequestAutoHours: null,
  closeRequestMessageId: null,
} as const;

/**
 * À la fermeture et au retour d'un ticket : sans cela, une relance, une demande
 * de fermeture ou une pause d'avant le refermerait ou le figerait à la réouverture.
 */
export const RESET_AUTOMATIONS = {
  ...CLEAR_CLOSE_REQUEST,
  inactivityAlertSent: false,
  inactivityAlertAt: null,
  paused: false,
  pausedUntil: null,
  pausedById: null,
} as const;

export async function pauseTicket(ticketId: string, durationKey: string, actorId: string): Promise<Date | null> {
  if (!(durationKey in PAUSE_DURATIONS)) throw new UserFacingError(m.tkr_err_unknown_duration({}));
  const ms = PAUSE_DURATIONS[durationKey];
  const until = ms === null ? null : new Date(Date.now() + ms);
  await prisma.ticket.update({ where: { id: ticketId }, data: { paused: true, pausedUntil: until, pausedById: actorId } });
  return until;
}

/** La relance d'inactivité repart de zéro : sans cela, un ticket resté en pause serait relancé aussitôt. */
export async function resumeTicket(ticketId: string): Promise<void> {
  await prisma.ticket.update({
    where: { id: ticketId },
    data: { paused: false, pausedUntil: null, pausedById: null, inactivityAlertSent: false },
  });
}

export const STAFF_NOTE_MAX_LENGTH = 1000;

export async function setStaffNote(ticketId: string, note: string, actorId: string): Promise<string | null> {
  const text = note.trim().slice(0, STAFF_NOTE_MAX_LENGTH);
  await prisma.ticket.update({
    where: { id: ticketId },
    data: text
      ? { staffNote: text, staffNoteById: actorId, staffNoteAt: new Date() }
      : { staffNote: null, staffNoteById: null, staffNoteAt: null },
  });
  return text || null;
}
