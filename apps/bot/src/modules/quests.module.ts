/**
 * Quêtes : le bot Rust les compte. Il ne lui manque que ce que Discord n'envoie pas, et qu'il
 * n'apprend que d'ici (`rework-rust/src/discord/games/economy/quests/relayed.rs`).
 */

import type { Client } from 'discord.js';
import { currentCascadeDepth, kotboEventBus, type KotboEventName } from '@kotbo/core';
import { tellRustBotEvent } from '../services/core/askRustBot.js';
import { isModuleEnabled } from '../services/core/moduleGate.js';
import { logger } from '../utils/logger.js';

const MODULE_NAME = 'economy';

const RELAYED_EVENTS = [
  'reputation:given',
  'giveaway:entry',
  'giveaway:winner',
  'level:up',
  'ticket:created',
  'suggestion:created',
  'member:join:invite',
] as const satisfies readonly KotboEventName[];

export function registerQuestsBusSubscribers(client: Client): void {
  for (const event of RELAYED_EVENTS) {
    kotboEventBus.subscribe(event, async (payload) => {
      const { guildId } = payload;
      // En mode distribué, tous les processus reçoivent l'événement : celui qui voit le serveur agit.
      if (!client.guilds.cache.has(guildId)) return;
      if (!(await isModuleEnabled(guildId, MODULE_NAME))) return;
      await tellRustBotEvent(MODULE_NAME, 'quest_event', guildId, { event, payload, cascade: currentCascadeDepth() });
    }, MODULE_NAME);
  }

  logger.info('Modules', `Quêtes enregistrées sur le bus d'events.`);
}
