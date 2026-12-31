/**
 * Sanctions portées au suivi confidentiel, tenu par le bot Rust : il regarde si la
 * personne a un dossier ouvert et prévient le modérateur et le référent.
 */
import type { Client } from 'discord.js';
import { tellRustBot } from '../services/core/askRustBot.js';
import { subscribeForModule } from '../services/core/moduleScope.js';

export function registerWellbeingWatch(client: Client): void {
  subscribeForModule('wellbeing', 'sanction:applied', async ({ guildId, targetId, moderatorId, moderatorTag, type }) => {
    if (!client.guilds.cache.has(guildId)) return;
    tellRustBot('wellbeing', 'cell_sanction', guildId, { targetId, moderatorId, moderatorTag, type });
  }, 'wellbeing-sanction-signal');
}
