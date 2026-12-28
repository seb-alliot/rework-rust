/**
 * Application d'un palier de difficulté au bestiaire et à la boutique.
 *
 * Le palier réécrit les fiches, il ne se relit pas en jeu. Le palier retenu est mémorisé sur
 * la configuration économique pour une seule raison : savoir de quel point de départ recalculer
 * la fois suivante. Sans lui, deux clics sur « Difficile » multiplieraient deux fois.
 *
 * Ce module ne touche jamais aux chiffres qui alimentent un module voisin : points de clan
 * versés à la victoire, butins dont l'objet donne de l'XP de niveau ou des points de clan,
 * prix des objets qui en vendent. Ces valeurs sont l'équilibrage du classement des clans et
 * des niveaux, pas celui du RPG.
 */

import prisma from '../../../utils/db.js';
import { parseMonsterDrops, type NormalizedDrop } from './rpgBestiaryPolicy.js';
import { hasModuleReward } from '../economyPolicy.js';
import { listGuildMonsters } from './rpgBestiaryService.js';
import {
  DEFAULT_DIFFICULTY,
  factorRatio,
  rescaleDropChance,
  rescaleItemPrice,
  rescaleRespawnHours,
  rescaleStats,
  sameStats,
  type Difficulty,
  type ScalableStats,
} from './rpgDifficultyPolicy.js';

export interface DifficultyPreviewRow {
  name: string;
  level: number;
  before: ScalableStats;
  after: ScalableStats;
}

export interface ApplyDifficultyResult {
  /** Fiches que le palier change réellement. */
  updated: number;
  /** Avant / après de chaque fiche touchée, pour annoncer l'effet avant de l'appliquer. */
  preview: DifficultyPreviewRow[];
  /** Butins laissés intacts parce qu'ils versent de l'XP de niveau ou des points de clan. */
  protectedDrops: number;
}

export interface PricePreviewRow {
  name: string;
  emoji: string;
  before: number;
  after: number;
}

export interface ApplyPriceDifficultyResult {
  updated: number;
  preview: PricePreviewRow[];
  /** Objets laissés intacts parce qu'ils vendent une récompense de module. */
  protectedItems: number;
  /**
   * Objets de la boutique hors de portée du palier, parce qu'ils viennent du catalogue
   * partagé. Sur un serveur qui n'a créé aucun objet, ils sont toute la boutique : sans ce
   * compte, la page annonçait un palier appliqué alors qu'aucun prix n'avait bougé.
   */
  catalogItems: number;
}

/**
 * Noms des objets dont le prix ou la chance de butin ne doivent pas bouger.
 *
 * Un butin désigne son objet par son nom, jamais par son identifiant : c'est donc par nom que
 * la protection se fait. Un objet protégé côté catalogue global l'est aussi localement, la
 * règle étant volontairement prudente.
 */
async function loadModuleRewardItemNames(guildId: string): Promise<Set<string>> {
  const items = await prisma.rpgItem.findMany({
    where: {
      OR: [{ guildId: null }, { guildId }],
      AND: { OR: [{ levelXpReward: { gt: 0 } }, { clanPointsReward: { gt: 0 } }] },
    },
    select: { name: true },
  });

  return new Set(items.map((item) => item.name));
}

function statsOf(source: ScalableStats): ScalableStats {
  return {
    health: source.health,
    attack: source.attack,
    defense: source.defense,
    speed: source.speed,
    xpReward: source.xpReward,
    coinReward: source.coinReward,
  };
}

function rescaleDrops(
  drops: NormalizedDrop[],
  protectedNames: Set<string>,
  from: Difficulty,
  to: Difficulty,
  level: number,
): { drops: NormalizedDrop[]; protectedCount: number; changed: boolean } {
  const coinRatio = factorRatio('coinReward', from, to, level);
  let protectedCount = 0;
  let changed = false;

  const next = drops.map((drop) => {
    if (protectedNames.has(drop.itemName)) {
      protectedCount += 1;
      return drop;
    }

    const rescaled: NormalizedDrop = {
      ...drop,
      chance: rescaleDropChance(drop.chance, from, to, level),
      coinBonus: Math.max(0, Math.round(drop.coinBonus * coinRatio)),
    };
    if (rescaled.chance !== drop.chance || rescaled.coinBonus !== drop.coinBonus) changed = true;
    return rescaled;
  });

  return { drops: next, protectedCount, changed };
}

/**
 * Applique un palier à toutes les créatures d'une catégorie.
 *
 * Un monstre global n'est jamais réécrit : comme partout ailleurs dans le bestiaire, il en est
 * déposé une copie locale, ce qui laisse le catalogue partagé intact et permet de revenir en
 * arrière fiche par fiche. Ses statistiques sont celles du catalogue, donc toujours au palier
 * `NORMAL` : un monstre ajouté au catalogue après coup ne doit pas être recalculé comme les
 * autres.
 *
 * Le palier retenu s'écrit dans la même transaction que les fiches. Séparés, un échec entre les
 * deux laisserait les créatures à un palier et la configuration à un autre.
 */
export async function applyBestiaryDifficulty(
  guildId: string,
  options: { isBoss: boolean; from: Difficulty; to: Difficulty; dryRun?: boolean },
): Promise<ApplyDifficultyResult> {
  const [monsters, protectedNames] = await Promise.all([
    listGuildMonsters(guildId, { isBoss: options.isBoss, includeDisabled: true }),
    loadModuleRewardItemNames(guildId),
  ]);

  const preview: DifficultyPreviewRow[] = [];
  let protectedDrops = 0;
  const writes = monsters.flatMap((monster) => {
    const from = monster.scope === 'GLOBAL' ? DEFAULT_DIFFICULTY : options.from;
    const stats = rescaleStats(monster, from, options.to, monster.level);
    const drops = rescaleDrops(parseMonsterDrops(monster.drops), protectedNames, from, options.to, monster.level);
    const bossRespawnHours = monster.isBoss && monster.bossRespawnHours !== null
      ? rescaleRespawnHours(monster.bossRespawnHours, from, options.to, monster.level)
      : monster.bossRespawnHours;

    protectedDrops += drops.protectedCount;

    const untouched = sameStats(monster, stats)
      && !drops.changed
      && bossRespawnHours === monster.bossRespawnHours;
    if (untouched) return [];

    preview.push({ name: monster.name, level: monster.level, before: statsOf(monster), after: stats });
    if (options.dryRun) return [];

    const payload = { ...stats, drops: drops.drops, bossRespawnHours };

    if (monster.guildId !== null) {
      return [prisma.rpgMonster.update({ where: { id: monster.id }, data: payload })];
    }

    return [prisma.rpgMonster.upsert({
      where: { guildId_name: { guildId, name: monster.name } },
      create: {
        guildId,
        name: monster.name,
        description: monster.description,
        emoji: monster.emoji,
        level: monster.level,
        isBoss: monster.isBoss,
        clanPoints: monster.clanPoints,
        firstKillCoinReward: monster.firstKillCoinReward,
        firstKillXpReward: monster.firstKillXpReward,
        firstKillItemName: monster.firstKillItemName,
        firstKillClanPoints: monster.firstKillClanPoints,
        firstKillRoleId: monster.firstKillRoleId,
        firstKillTitleId: monster.firstKillTitleId,
        winTitleId: monster.winTitleId,
        enabled: monster.enabled,
        ...payload,
      },
      update: payload,
    })];
  });

  if (options.dryRun) return { updated: preview.length, preview, protectedDrops };

  await prisma.$transaction([
    ...writes,
    prisma.economyConfig.update({
      where: { guildId },
      data: options.isBoss ? { bossDifficulty: options.to } : { monsterDifficulty: options.to },
    }),
  ]);

  return { updated: writes.length, preview, protectedDrops };
}

/**
 * Applique un palier au prix des objets de la boutique.
 *
 * Seuls les objets créés par le serveur sont concernés : contrairement au bestiaire, le
 * catalogue d'objets livré de base n'a pas de mécanisme de copie locale - les inventaires, les
 * recettes et les offres du marché noir désignent un objet par son identifiant, qu'une copie
 * ferait diverger. Les objets qui vendent de l'XP de niveau ou des points de clan gardent
 * aussi leur prix, exactement comme ils sortent du marché noir : ce prix est l'équilibrage.
 */
export async function applyShopDifficulty(
  guildId: string,
  options: { from: Difficulty; to: Difficulty; dryRun?: boolean },
): Promise<ApplyPriceDifficultyResult> {
  const [items, catalogItems] = await Promise.all([
    prisma.rpgItem.findMany({
      where: { guildId },
      select: { id: true, name: true, emoji: true, price: true, levelRequired: true, levelXpReward: true, clanPointsReward: true },
      orderBy: [{ price: 'asc' }, { name: 'asc' }],
    }),
    prisma.rpgItem.count({ where: { guildId: null } }),
  ]);

  const preview: PricePreviewRow[] = [];
  let protectedItems = 0;

  const writes = items.flatMap((item) => {
    if (hasModuleReward(item)) {
      protectedItems += 1;
      return [];
    }

    const price = rescaleItemPrice(item.price, options.from, options.to, item.levelRequired);
    if (price === item.price) return [];

    preview.push({ name: item.name, emoji: item.emoji, before: item.price, after: price });
    if (options.dryRun) return [];

    return [prisma.rpgItem.update({ where: { id: item.id }, data: { price } })];
  });

  if (options.dryRun) return { updated: preview.length, preview, protectedItems, catalogItems };

  await prisma.$transaction([
    ...writes,
    prisma.economyConfig.update({ where: { guildId }, data: { shopDifficulty: options.to } }),
  ]);

  return { updated: writes.length, preview, protectedItems, catalogItems };
}

export interface BattleSample {
  battles: number;
  wins: number;
}
