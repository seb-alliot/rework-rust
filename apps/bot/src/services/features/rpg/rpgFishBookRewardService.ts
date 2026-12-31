/**
 * Récompenses du carnet de pêche : une par rareté terminée, et une pour le carnet complet.
 *
 * Le versement se fait à la prise qui termine le palier, mais aussi à l'ouverture du carnet :
 * un joueur qui avait déjà tout pêché avant l'arrivée des récompenses les touche sans avoir
 * à relancer sa ligne, et un palier ajouté plus tard par le serveur se rattrape de même.
 */

import type { Client } from 'discord.js';
import prisma from '../../../utils/db.js';
import { resolveGuildLocale } from '../../../utils/i18n.js';
import * as m from '../../../lib/paraglide/messages.js';
import { firstKillRoleProblem } from './rpgFirstKillService.js';
import {
  DEFAULT_FISH_BOOK_REWARDS,
  FISH_BOOK_TIERS,
  normalizeFishBookReward,
  type FishBookReward,
  type FishBookRewardInput,
  type FishBookTier,
} from './rpgFishBook.js';
import { assertGuildTitle } from './rpgTitleService.js';

export type FishBookRewardView = FishBookReward & {
  tier: FishBookTier;
  /** Faux tant que le serveur n'a rien réglé : c'est la récompense par défaut qui vaut. */
  custom: boolean;
  titleName: string | null;
};

export async function getFishBookRewards(guildId: string): Promise<FishBookRewardView[]> {
  const rows = await prisma.rpgFishBookReward.findMany({
    where: { guildId },
    include: { title: { select: { name: true } } },
  });
  const byTier = new Map(rows.map((row) => [row.tier, row]));

  return FISH_BOOK_TIERS.map((tier) => {
    const row = byTier.get(tier);
    if (!row) return { tier, ...DEFAULT_FISH_BOOK_REWARDS[tier], custom: false, titleName: null };
    return {
      tier,
      coinReward: row.coinReward,
      xpReward: row.xpReward,
      clanPoints: row.clanPoints,
      itemName: row.itemName,
      roleId: row.roleId,
      titleId: row.titleId,
      custom: true,
      titleName: row.title?.name ?? null,
    };
  });
}

async function findRewardItem(guildId: string, name: string) {
  // L'objet du serveur l'emporte sur le livré du même nom, comme pour les butins.
  const items = await prisma.rpgItem.findMany({
    where: { name, OR: [{ guildId: null }, { guildId }] },
    select: { id: true, emoji: true, guildId: true },
  });
  return items.find((candidate) => candidate.guildId !== null) ?? items[0] ?? null;
}

export async function saveFishBookReward(
  client: Client | null,
  guildId: string,
  tier: FishBookTier,
  input: FishBookRewardInput,
): Promise<FishBookReward> {
  const reward = normalizeFishBookReward(input);
  const locale = await resolveGuildLocale(guildId);

  if (reward.itemName && !(await findRewardItem(guildId, reward.itemName))) {
    throw new Error(m.x5_dungeon_unknown_item({ name: reward.itemName }, { locale }));
  }
  await assertGuildTitle(guildId, reward.titleId);
  if (reward.roleId) {
    const guild = client ? client.guilds.cache.get(guildId) ?? await client.guilds.fetch(guildId).catch(() => null) : null;
    if (!guild) throw new Error(m.x5_guild_not_found({}, { locale }));
    const role = guild.roles.cache.get(reward.roleId) ?? await guild.roles.fetch(reward.roleId).catch(() => null);
    const problem = firstKillRoleProblem(guild, role, locale);
    if (problem) throw new Error(problem);
  }

  await prisma.rpgFishBookReward.upsert({
    where: { guildId_tier: { guildId, tier } },
    create: { guildId, tier, ...reward },
    update: reward,
  });
  return reward;
}

/** Rend au palier sa récompense par défaut. */
export async function resetFishBookReward(guildId: string, tier: FishBookTier): Promise<void> {
  await prisma.rpgFishBookReward.deleteMany({ where: { guildId, tier } });
}
