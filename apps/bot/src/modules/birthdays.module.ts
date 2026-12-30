/**
 * Anniversaires - oubli de la date au départ du membre.
 *
 * L'abonnement n'est volontairement pas rattaché au module : la date d'un
 * membre qui quitte le serveur est effacée même si le module a été éteint
 * entre-temps. Elle revient en revanche au bot Rust s'il a repris le module.
 */

import { kotboEventBus } from '@kotbo/core';
import { isOwnedByRust } from '../services/core/rustOwnership.js';
import { removeBirthday } from '../services/features/birthdayService.js';
import { logger } from '../utils/logger.js';

const MODULE_NAME = 'birthdays';

export function registerBirthdayBusSubscribers(): void {
  kotboEventBus.subscribe('member:leave', async (payload) => {
    if (isOwnedByRust(MODULE_NAME)) return;
    await removeBirthday(payload.guildId, payload.userId);
  }, MODULE_NAME);

  logger.info('Modules', `Module "${MODULE_NAME}" enregistre sur le bus d'events.`);
}
