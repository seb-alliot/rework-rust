/**
 * Configuration du module Ranked (RP compétitif).
 *
 * La config est lue à chaque gain d'XP : elle est donc mise en cache comme
 * `LevelConfig`, avec la même invalidation explicite après écriture. Laisser
 * expirer le TTL ferait tourner la guilde une minute sur ses anciens réglages.
 */

import type { RankedConfig } from '@prisma/client';
import { normalizeRankedLadder, type RankedLadder } from '@kotbo/shared';
import prisma, { prismaRead } from '../../../utils/db.js';
import { upsertRetryingRace } from '../../../utils/upsertRetry.js';
import { cache } from '../../../utils/cache.js';

const CONFIG_TTL_SECONDS = 60;

function configCacheKey(guildId: string): string {
  return `guild:${guildId}:ranked_config`;
}

function ladderCacheKey(guildId: string): string {
  return `guild:${guildId}:ranked_ladder`;
}

function tierRolesCacheKey(guildId: string): string {
  return `guild:${guildId}:ranked_tier_roles`;
}

async function getOrCreateRankedConfig(guildId: string): Promise<RankedConfig> {
  const key = configCacheKey(guildId);
  const cached = await cache.get<RankedConfig>(key);
  if (cached) return cached;

  let config = await prismaRead.rankedConfig.findUnique({ where: { guildId } });

  if (!config) {
    // La guilde doit exister avant la config, qui en dépend par clé étrangère.
    await upsertRetryingRace(() => prisma.guild.upsert({ where: { id: guildId }, update: {}, create: { id: guildId } }));
    config = await prisma.rankedConfig.create({ data: { guildId } });
  }

  await cache.set(key, config, CONFIG_TTL_SECONDS);
  return config;
}

/**
 * Lecture tolérante à l'échec, pour tout ce qui se greffe sur un chemin chaud
 * (gain d'XP, réaction) : une base momentanément indisponible doit désactiver
 * le RP, pas faire échouer le message.
 */
async function getRankedConfigSafe(guildId: string): Promise<RankedConfig | null> {
  return getOrCreateRankedConfig(guildId).catch(() => null);
}

export async function invalidateRankedConfigCache(guildId: string): Promise<void> {
  await cache.delete(configCacheKey(guildId));
  await cache.delete(ladderCacheKey(guildId));
  await cache.delete(tierRolesCacheKey(guildId));
}

/** Échelle effective de la guilde : la sienne si elle en a une, sinon celle par défaut. */
export async function getGuildLadder(guildId: string): Promise<RankedLadder> {
  const key = ladderCacheKey(guildId);
  const cached = await cache.get<RankedLadder>(key);
  if (cached) return cached;

  const config = await getRankedConfigSafe(guildId);
  const ladder = normalizeRankedLadder(config?.ladder ?? null);

  await cache.set(key, ladder, CONFIG_TTL_SECONDS);
  return ladder;
}
