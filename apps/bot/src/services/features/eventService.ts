import type { Client, TextChannel } from 'discord.js';
import prisma from '../../utils/db.js';
import { UserFacingError } from '../../utils/userFacingError.js';
import { logger } from '../../utils/logger.js';

import { removeCustomEventFromDiscord, syncCustomDiscordEvent } from './customEventDiscord.js';
import { mergeEventConfig } from './customEventUpdate.js';
import { closeOpenEggs } from './seasonalEventService.js';

export async function deleteEvent(client: Client, eventId: string) {
  const event = await prisma.event.findUnique({
    where: { id: eventId },
    select: { channelId: true, messageId: true, type: true }
  });
  if (event?.type === 'EGG_HUNT') await closeOpenEggs(client, eventId).catch((err: unknown) => logger.error('EventsService', 'Œufs non retirés:', err));

  if (event && event.channelId && event.messageId) {
    try {
      const channel = await client.channels.fetch(event.channelId).catch(() => null) as TextChannel | null;
      if (channel) {
        const message = await channel.messages.fetch(event.messageId).catch(() => null);
        if (message) {
          await message.delete().catch(() => null);
        }
      }
    } catch (err) {
      logger.error('EventsService', 'Failed to delete Discord message for event:', err);
    }
  }

  const deleted = await prisma.event.delete({ where: { id: eventId } });
  await removeCustomEventFromDiscord(client, deleted);
  return deleted;
}

// ============================================================================
// ÉVÉNEMENTS CUSTOM (Discord Scheduled Event + Annonce)
// ============================================================================

/** Un événement ne se lie qu'à un formulaire de son serveur. */
export async function assertGuildForm(guildId: string, formId: unknown): Promise<void> {
  if (!formId) return;
  const form = typeof formId === 'string'
    ? await prisma.customForm.findFirst({ where: { id: formId, guildId }, select: { id: true } })
    : null;
  if (!form) throw new UserFacingError('Formulaire introuvable sur ce serveur');
}

export async function createCustomEvent(
  client: Client,
  guildId: string,
  data: {
    title: string;
    description?: string;
    announcementChannelId?: string;
    formId?: string;
    startTime?: string;
    endTime?: string;
    createDiscordEvent?: boolean;
    location?: string;
    maxEntries?: number;
    reminderMinutes?: number;
    type?: 'CUSTOM' | 'TOURNAMENT';
  }
) {
  await assertGuildForm(guildId, data.formId);
  const event = await prisma.event.create({
    data: {
      guildId,
      title: data.title,
      description: data.description,
      type: data.type === 'TOURNAMENT' ? 'TOURNAMENT' : 'CUSTOM',
      status: 'DRAFT',
      announcementChannelId: data.announcementChannelId,
      formId: data.formId || null,
      triggerType: data.startTime ? 'SCHEDULED' : null,
      triggerValue: data.startTime || null,
      triggerStatus: data.startTime ? 'PENDING' : 'TRIGGERED',
      // Relus à la publication : sans eux, l'annonce recréait un événement Discord refusé à la création.
      config: mergeEventConfig(null, data),
    },
  });

  if (data.createDiscordEvent && data.startTime) await syncCustomDiscordEvent(client, event.id, { create: true });

  return prisma.event.findUnique({ where: { id: event.id } });
}
