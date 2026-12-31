/** Œufs d'une chasse supprimée depuis le MCP. Le reste est dans `rework-rust/src/discord/community/events/`. */
import type { Client } from 'discord.js';
import prisma from '../../utils/db.js';
import { fetchGuildChannel } from '../../utils/panelMessage.js';

/** Retire les œufs encore posés d'une chasse. */
export async function closeOpenEggs(client: Client, eventId: string): Promise<void> {
  const open = await prisma.eventEgg.findMany({ where: { eventId, closedAt: null }, select: { id: true, guildId: true, channelId: true, messageId: true } });
  for (const egg of open) {
    if (egg.messageId) {
      const channel = await fetchGuildChannel(client, egg.guildId, egg.channelId).catch(() => null);
      if (channel && 'messages' in channel) await channel.messages.delete(egg.messageId).catch(() => null);
    }
    await prisma.eventEgg.update({ where: { id: egg.id }, data: { closedAt: new Date() } });
  }
}
