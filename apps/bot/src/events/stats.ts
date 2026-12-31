import { Client } from 'discord.js';
import { tellRustBot } from '../services/core/askRustBot.js';

export async function updateGuildStats(client: Client, guildId: string): Promise<void> {
  // Appelé aussi par le dashboard, hors des écouteurs : un seul bot renomme.
  return tellRustBot('analytics', 'stat_channels_rename', guildId);
}
