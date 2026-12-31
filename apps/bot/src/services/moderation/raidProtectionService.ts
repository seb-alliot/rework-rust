import prisma from '../../utils/db.js';
import { cache } from '../../utils/cache.js';
import type { Prisma, RaidProtectionConfig } from '@prisma/client';
import { syncRaidLog } from './raidLogService.js';

// ── Config (cache 60s, même pattern que getCachedGuild) ───────────────────────

export async function getRaidProtectionConfig(guildId: string): Promise<RaidProtectionConfig | null> {
  const cacheKey = `guild:${guildId}:raidprotection`;
  let config = await cache.get<RaidProtectionConfig>(cacheKey);
  if (!config) {
    config = await prisma.raidProtectionConfig.findUnique({ where: { guildId } });
    if (config) await cache.set(cacheKey, config, 60);
  }
  return config;
}

// La colonne JSON de Shield ne se type pas comme les autres : Prisma veut une
// valeur JSON en écriture, ou Prisma.DbNull pour la vider.
type RaidProtectionPatch = Partial<Omit<RaidProtectionConfig, 'guildId' | 'createdAt' | 'updatedAt' | 'shieldState'>> & {
  shieldState?: Prisma.InputJsonValue | typeof Prisma.DbNull;
};

export async function upsertRaidProtectionConfig(guildId: string, data: RaidProtectionPatch): Promise<RaidProtectionConfig> {
  const config = await prisma.raidProtectionConfig.upsert({
    where: { guildId },
    create: { guildId, ...data } as Prisma.RaidProtectionConfigUncheckedCreateInput,
    update: data as Prisma.RaidProtectionConfigUncheckedUpdateInput,
  });
  await cache.delete(`guild:${guildId}:raidprotection`);
  // Toute écriture du mode raid ou du niveau Shield passe ici.
  if ('raidModeActive' in data || 'shieldLevel' in data) await syncRaidLog(config);
  return config;
}

// ── Anti-raid : suivi des arrivées (fenêtre glissante en mémoire) ─────────────

// guildId -> timestamps
