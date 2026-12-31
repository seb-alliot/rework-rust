import type { Client } from 'discord.js';
import { forwardBusinessEvents } from '../services/features/workflow/forwardToRust.js';
import { logger } from '../utils/logger.js';

/** Les automatisations tournent dans le bot Rust : il ne lui manque que les événements nés ici. */

const MODULE_NAME = 'workflow';

export function registerWorkflowBusSubscribers(client: Client): void {
  forwardBusinessEvents(client, MODULE_NAME);
  logger.info('Modules', `Module "${MODULE_NAME}" enregistré sur le bus d'events.`);
}
