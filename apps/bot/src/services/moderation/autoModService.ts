import type { AutoModConfig } from '@prisma/client';
import prisma from '../../utils/db.js';

// Cache for AutoMod configs: key is guildId, value is the config object
const autoModConfigsCache = new Map<string, AutoModConfig>();

/**
 * Invalide le cache de configuration AutoMod pour une guilde
 */
export function invalidateAutoModCache(guildId: string) {
  autoModConfigsCache.delete(guildId);
}

/**
 * Récupère ou initialise la configuration AutoMod d'une guilde
 */
export async function getOrCreateAutoModConfig(guildId: string): Promise<AutoModConfig> {
  let config: AutoModConfig | null | undefined = autoModConfigsCache.get(guildId);
  if (!config) {
    config = await prisma.autoModConfig.findUnique({
      where: { guildId },
    });

    if (!config) {
      config = await prisma.autoModConfig.create({
        data: {
          guildId,
          discordAutoModEnabled: true,
          spamEnabled: false,
          spamLimit: 5,
          spamIntervalSeconds: 5,
          spamAction: 'TIMEOUT',
          linksEnabled: false,
          linksAction: 'DELETE_AND_WARN',
          capsEnabled: false,
          capsThresholdPercent: 80,
          capsMinLength: 10,
          emojisEnabled: false,
          emojisLimit: 10,
          mentionsEnabled: false,
          mentionsLimit: 5,
          ghostPingEnabled: false,
          ghostPingAction: 'ALERT',
          antiEveryoneEnabled: false,
          antiEveryoneAction: 'DELETE_AND_WARN',
          customWordsEnabled: false,
          customWordsAction: 'BLOCK',
          customWords: [],
          customWordsAllowList: [],
          customWordsTimeoutSec: 60,
          profanityEnabled: false,
          profanityPresetProfanity: true,
          profanityPresetSexual: true,
          profanityPresetSlurs: true,
          profanityAction: 'BLOCK',
          profanityAllowList: [],
          profanityTimeoutSec: 60,
          inviteFilterEnabled: false,
          inviteFilterAction: 'BLOCK',
          inviteFilterAllowedGuilds: [],
          inviteFilterTimeoutSec: 60,
          antiBotEnabled: false,
          antiBotAction: 'KICK',
          antiBotBypassUsers: [],
        },
      });
    } else if (!config.discordAutoModEnabled) {
      config = await prisma.autoModConfig.update({
        where: { guildId },
        data: { discordAutoModEnabled: true },
      });
    }
    autoModConfigsCache.set(guildId, config);
  }
  return config;
}

// ── Autorisation ponctuelle d'un bot (/bypass bot) ──────────────────────────
// Le propriétaire autorise un bot à rejoindre UNE fois, dans les 10 minutes.
// Rangée dans le cache partagé : le shard qui voit l'arrivée n'est pas
// forcément celui qui a reçu la commande.
