import { Prisma } from '@prisma/client';
import { withoutCoinGain } from '../analytics/coinGainTracking.js';
import prisma from '../../utils/db.js';
import { DEFAULT_WORK_REWARD, rpgRules, type RpgRules } from '@kotbo/shared';
import { upsertRetryingRace } from '../../utils/upsertRetry.js';
import { logger } from '../../utils/logger.js';
import { normalizeRpgGuildLevel, type ShopModuleState } from './economyPolicy.js';
import { seedRpgContent } from './rpg/rpgSeedService.js';
import { SKILL_POINTS_PER_LEVEL } from './rpg/rpgSkillTree.js';
import { ALL_EQUIPMENT_SLOTS, SLOT_ITEM_FIELD, slotHoldingItem } from './rpg/rpgEquipment.js';
import { addInventoryQuantity, lockRpgProfile, takeInventoryQuantity } from './rpg/rpgInventoryWrites.js';
import { deleteAllGuildTitles } from './rpg/rpgTitleService.js';
import { LocalizedError } from '../../utils/userFacingError.js';
import * as m from '../../lib/paraglide/messages.js';

/** Règles du RPG du serveur (arène, coûts des services, progression), bornées. */
export async function getRpgRules(guildId: string): Promise<RpgRules> {
  return rpgRules(await getOrCreateEconomyConfig(guildId));
}

/**
 * Gets or creates the global/local economy configuration for a guild.
 */
export async function getOrCreateEconomyConfig(guildId: string) {
  const config = await prisma.economyConfig.findUnique({
    where: { guildId }
  });

  if (config) return config;

  // `upsert` plutôt que `create` : deux interactions simultanées du même serveur
  // (deux membres qui ouvrent `/rpg` en même temps) passaient toutes les deux le
  // `findUnique` ci-dessus et la seconde plantait sur la contrainte d'unicité.
  return upsertRetryingRace(() => prisma.economyConfig.upsert({
    where: { guildId },
    update: {},
    create: {
      guildId,
      enabled: false,
      rpgEnabled: false,
      guildsEnabled: false,
      shopEnabled: false,
      currencyName: 'KotboCoins',
      currencyEmoji: '🪙',
      currencyIcon: null,
      dailyRewardMin: 50,
      dailyRewardMax: 150,
      dailyCooldownHour: 20,
      adventureCooldownMin: 30,
      maxEnergy: 100,
      energyRecoveryPerHour: 10,
      maxBetAmount: 1000,
      maxDailyBets: 20,
      maxTransferAmount: 5000,
      transferCooldownMin: 15,
      ...DEFAULT_WORK_REWARD
    }
  }));
}

/**
 * Injecte le catalogue RPG par défaut (objets, monstres, événements, recettes).
 * Conservé sous ce nom pour les appelants historiques ; le contenu vit désormais dans
 * `rpg/rpgContent.ts` et le seed incrémental dans `rpg/rpgSeedService.ts`.
 */
export function seedDefaults(): Promise<void> {
  return seedRpgContent();
}

/**
 * Une ligne d'inventaire à zéro ou en négatif peut subsister d'anciennes écritures
 * concurrentes : elle est masquée plutôt que supprimée, pour ne toucher à aucune donnée.
 */
const RPG_PROFILE_INCLUDE = {
  rpgGuild: true,
  inventory: {
    where: { quantity: { gt: 0 } },
    include: { item: true }
  }
} satisfies Prisma.RpgProfileInclude;

/**
 * Gets or creates the RPG and economy profile for a user.
 */
export async function getOrCreateRpgProfile(guildId: string, userId: string) {
  await seedDefaults(); // Make sure defaults are loaded

  let profile = await prisma.rpgProfile.findUnique({
    where: { guildId_userId: { guildId, userId } },
    include: RPG_PROFILE_INCLUDE
  });

  if (!profile) {
    // `upsert` : deux clics d'un nouveau joueur passaient tous deux le `findUnique` et le
    // second échouait sur la contrainte d'unicité.
    profile = await upsertRetryingRace(() => prisma.rpgProfile.upsert({
      where: { guildId_userId: { guildId, userId } },
      update: {},
      create: {
        guildId,
        userId,
        balance: 0,
        level: 1,
        xp: 0,
        health: 100,
        maxHealth: 100,
        energy: 100,
        attack: 10,
        defense: 10,
        speed: 10
      },
      include: RPG_PROFILE_INCLUDE
    }));
  }

  // Auto recovery of health and energy based on time elapsed since the last energy tick.
  // NB: this uses a dedicated `lastEnergyTick` timestamp rather than `updatedAt`, because
  // `updatedAt` is bumped by any write to the row (pay, gambling, shop...) which would
  // otherwise silently reset the regen window and make energy appear to never recover.
  const now = Date.now();
  const lastTick = (profile.lastEnergyTick ?? profile.updatedAt).getTime();
  const diffHours = (now - lastTick) / (1000 * 60 * 60);

  // Defensive clamp: energy should never be negative (guarded atomically at the source now),
  // but repair any pre-existing corrupted rows so regen math behaves.
  const safeEnergy = Math.max(0, profile.energy);

  if (diffHours >= 0.1) {
    const config = await getOrCreateEconomyConfig(guildId);

    // Recover health (e.g. 5 HP per hour) and energy
    const hpToRecover = Math.floor(diffHours * 5);
    const energyToRecover = Math.floor(diffHours * config.energyRecoveryPerHour);

    if (hpToRecover > 0 || energyToRecover > 0 || safeEnergy !== profile.energy) {
      // Gain relatif et conditionné au tick lu : une écriture absolue écrasait une potion
      // bue ou un combat lancé depuis une autre fenêtre entre la lecture et l'écriture.
      const regenerated = await prisma.$executeRaw`
        UPDATE "rpg_profiles"
        SET "health" = GREATEST("health", LEAST("maxHealth", "health" + ${hpToRecover})),
            "energy" = GREATEST(0, LEAST(${config.maxEnergy} + GREATEST(0, "bonusMaxEnergy"), GREATEST(0, "energy") + ${energyToRecover})),
            "lastEnergyTick" = ${new Date(now)}
        WHERE "id" = ${profile.id}
          AND ${profile.lastEnergyTick === null
            ? Prisma.sql`"lastEnergyTick" IS NULL`
            : Prisma.sql`"lastEnergyTick" = ${profile.lastEnergyTick}`}
      `;

      if (regenerated > 0) {
        profile = await prisma.rpgProfile.findUniqueOrThrow({
          where: { id: profile.id },
          include: RPG_PROFILE_INCLUDE
        });
      }
    }
  }

  return profile;
}

/** XP nécessaire pour passer du niveau `level` au suivant. */
export function xpRequiredForLevel(level: number): number {
  return level * 100;
}

/**
 * Checks if a player has leveled up and updates their stats.
 *
 * Boucle sur les paliers : un gain d'XP important (boss, drop admin) peut couvrir
 * plusieurs niveaux d'un coup, et l'ancienne version n'en accordait qu'un seul en
 * laissant le surplus bloqué jusqu'au prochain gain d'XP.
 */
export async function checkLevelUp(guildId: string, userId: string) {
  // Croissance automatique volontairement faible (+1 par stat) : l'essentiel de la
  // progression passe désormais par les points à répartir, qui rendent chaque personnage
  // différent au lieu de faire monter tout le monde sur la même courbe.
  const AUTO_STATS_INCREASE = 1;
  const MAX_HEALTH_INCREASE = 8;
  const MAX_LEVELS_PER_CALL = 100; // garde-fou contre une boucle infinie sur données corrompues
  const { statPointsPerLevel } = await getRpgRules(guildId);

  // Tout s'écrit par incrément, sous condition que le niveau n'ait pas bougé depuis la
  // lecture : réécrire l'XP et les stats lues effaçait un gain d'XP ou un point investi
  // entre-temps, et deux montées simultanées se seraient accordées deux fois. Si la
  // condition échoue, un autre appel est passé : on relit et on recommence.
  for (let attempt = 0; attempt < 3; attempt += 1) {
    const profile = await prisma.rpgProfile.findUnique({
      where: { guildId_userId: { guildId, userId } }
    });

    if (!profile) return null;

    let level = profile.level;
    let consumedXp = 0;
    let gained = 0;

    while (profile.xp - consumedXp >= xpRequiredForLevel(level) && gained < MAX_LEVELS_PER_CALL) {
      consumedXp += xpRequiredForLevel(level);
      level += 1;
      gained += 1;
    }

    if (gained === 0) return null;

    const applied = await prisma.rpgProfile.updateMany({
      where: { id: profile.id, level: profile.level, xp: { gte: consumedXp } },
      data: {
        level: { increment: gained },
        xp: { decrement: consumedXp },
        maxHealth: { increment: MAX_HEALTH_INCREASE * gained },
        attack: { increment: AUTO_STATS_INCREASE * gained },
        defense: { increment: AUTO_STATS_INCREASE * gained },
        speed: { increment: AUTO_STATS_INCREASE * gained },
        statPoints: { increment: statPointsPerLevel * gained },
        // Deux monnaies de progression distinctes : les points de caractéristiques montent
        // les stats de base, les points de compétence achètent des nœuds d'arbre. Les
        // confondre ferait de l'arbre un second curseur de statistiques.
        skillPoints: { increment: SKILL_POINTS_PER_LEVEL * gained }
      }
    });
    if (applied.count === 0) continue;

    const leveled = await prisma.rpgProfile.findUnique({ where: { id: profile.id } });
    if (!leveled) return level;

    // Le soin complet vise les PV max effectifs : `maxHealth` ne porte que la base, et y
    // plafonner laissait de côté ce qu'apportent équipement, enchantements, arbre et titre.
    // Calculé après la montée, qui peut ouvrir un emplacement d'accessoire.
    const { loadEffectiveStats } = await import('./combatService.js');
    const { maxHealth } = await loadEffectiveStats(leveled);
    await prisma.rpgProfile.update({ where: { id: profile.id }, data: { health: maxHealth } });

    logger.info('EconomyService', `Player ${userId} leveled up to Level ${level} in Guild ${guildId}`);
    return level;
  }

  return null;
}

/**
 * État des modules dont la boutique vend les récompenses.
 *
 * Lu à chaque affichage et à chaque achat : un module éteint entre-temps doit retirer ses
 * objets de la vente sans qu'on ait à toucher au catalogue.
 */
export async function getShopModuleState(guildId: string): Promise<ShopModuleState> {
  const [levelConfig, guild, economy] = await Promise.all([
    prisma.levelConfig.findUnique({ where: { guildId }, select: { enabled: true } }),
    prisma.guild.findUnique({ where: { id: guildId }, select: { clansEnabled: true, clanPointsFromRpg: true } }),
    prisma.economyConfig.findUnique({ where: { guildId }, select: { enabled: true, raidEnabled: true } }),
  ]);

  return {
    levelingEnabled: levelConfig?.enabled ?? false,
    clanPointsEnabled: Boolean(guild?.clansEnabled && guild.clanPointsFromRpg),
    raidEnabled: Boolean(economy?.enabled && economy.raidEnabled),
  };
}

export const RPG_GUILD_NAME_MIN = 3;
export const RPG_GUILD_NAME_MAX = 32;

/**
 * Fait passer à une guilde les paliers que son XP accumulée lui ouvre.
 *
 * L'écriture est conditionnée à l'état exact qui a servi au calcul : deux versements
 * simultanés ne peuvent donc pas se recouvrir. Le perdant ne fait rien, et ce n'est pas
 * grave - l'XP, elle, est bien en base, et le versement suivant la convertira.
 */
async function levelUpRpgGuild(rpgGuildId: string, current: { level: number; xp: number }) {
  const next = normalizeRpgGuildLevel(current);
  if (next.level === current.level) return { level: current.level, levelUp: null };

  const applied = await prisma.rpgGuild.updateMany({
    where: { id: rpgGuildId, level: current.level, xp: current.xp },
    data: { level: next.level, xp: next.xp },
  });
  if (applied.count === 0) return { level: current.level, levelUp: null };

  return { level: next.level, levelUp: next.level };
}

/**
 * Crédite une guilde RPG de l'XP gagnée collectivement, et rend le niveau atteint.
 *
 * C'est le pendant des points de clan pour les serveurs qui jouent en équipes du jeu : sans
 * ça, abattre le boss du raid ne rapportait rien à la guilde elle-même, qui ne montait qu'à
 * coups de dépôts au trésor.
 *
 * Le gain est ajouté par incrément et non réécrit à partir d'une lecture : un raid et une
 * quête qui se terminent dans la même seconde créditeraient sinon la même guilde à partir
 * du même état, et l'un des deux gains disparaîtrait.
 */
export async function awardRpgGuildXp(rpgGuildId: string, amount: number): Promise<{ level: number; levelUp: number | null } | null> {
  const gain = Math.max(0, Math.trunc(Number(amount) || 0));
  if (gain === 0) return null;

  // Une guilde dissoute entre le dernier assaut et le versement ne doit pas faire échouer
  // la distribution du reste des récompenses.
  const bumped = await prisma.rpgGuild.updateMany({
    where: { id: rpgGuildId },
    data: { xp: { increment: gain } },
  });
  if (bumped.count === 0) return null;

  const rpgGuild = await prisma.rpgGuild.findUnique({ where: { id: rpgGuildId }, select: { level: true, xp: true } });
  if (!rpgGuild) return null;

  return levelUpRpgGuild(rpgGuildId, rpgGuild);
}

export type RestoredLevelUpCoins = { players: number; coins: number };

/**
 * Recrée les profils RPG des membres ayant au moins un niveau, avec pour seul acquis les
 * KotboCoins gagnés à leurs montées de niveau.
 *
 * Ces pièces récompensent l'activité sur le serveur et sont créditées par le module de
 * niveaux, pas par le RPG : les effacer avec les profils ferait payer aux membres une remise
 * à zéro qui ne concerne pas la progression qui les leur a values.
 */
async function restoreLevelUpCoins(guildId: string): Promise<RestoredLevelUpCoins> {
  const { totalLevelUpCoins } = await import('../progression/levelingService.js');

  const leveled = await prisma.memberLevel.findMany({
    where: { guildId, level: { gt: 0 } },
    select: { userId: true, level: true }
  });
  if (leveled.length === 0) return { players: 0, coins: 0 };

  const profiles = leveled.map(({ userId, level }) => ({
    guildId,
    userId,
    balance: totalLevelUpCoins(level)
  }));

  // `skipDuplicates` : un joueur peut recréer son profil entre la suppression et cet insert.
  const created = await prisma.rpgProfile.createMany({ data: profiles, skipDuplicates: true });
  const coins = profiles.reduce((total, profile) => total + profile.balance, 0);

  logger.info('EconomyService', `Restitution de ${coins} KotboCoins de niveau a ${created.count} profil(s) sur la guilde ${guildId}`);
  return { players: created.count, coins };
}

/**
 * Réinitialise certains éléments ou toute l'économie RPG pour une guilde.
 */
export async function adminResetGuildEconomy(guildId: string, component: 'all' | 'profiles' | 'items' | 'config' | 'guilds' | 'bestiary' | 'titles') {
  let restored: RestoredLevelUpCoins = { players: 0, coins: 0 };

  // Les paliers de difficulté décrivent le bestiaire et la boutique, pas le rythme de
  // l'économie : les oublier en réinitialisant la seule configuration laisserait des fiches
  // déjà réécrites face à un palier revenu à « moyen », et le clic suivant les multiplierait
  // une seconde fois. « Tout réinitialiser » vide aussi les créatures et les objets : là, les
  // paliers n'ont plus rien à décrire et repartent de zéro avec le reste.
  const keptDifficulty = component === 'config'
    ? await prisma.economyConfig.findUnique({
      where: { guildId },
      select: { bossDifficulty: true, monsterDifficulty: true, shopDifficulty: true }
    })
    : null;

  if (component === 'config' || component === 'all') {
    await prisma.economyConfig.deleteMany({
      where: { guildId }
    });
  }

  if (component === 'items' || component === 'all') {
    // Les statistiques étant dérivées, il suffit de libérer les emplacements : aucun bonus
    // n'a été incorporé aux colonnes, donc il n'y a rien à recalculer.
    const guildItems = await prisma.rpgItem.findMany({
      where: { guildId },
      select: { id: true, name: true }
    });
    const itemIds = guildItems.map((item) => item.id);

    if (itemIds.length > 0) {
      await prisma.rpgProfile.updateMany({
        where: { guildId, weaponId: { in: itemIds } },
        data: { weaponId: null }
      });
      await prisma.rpgProfile.updateMany({
        where: { guildId, armorId: { in: itemIds } },
        data: { armorId: null }
      });
      await prisma.rpgProfile.updateMany({
        where: { guildId, accessoryId: { in: itemIds } },
        data: { accessoryId: null }
      });
      await prisma.rpgProfile.updateMany({
        where: { guildId, accessory2Id: { in: itemIds } },
        data: { accessory2Id: null }
      });
      await prisma.rpgProfile.updateMany({
        where: { guildId, accessory3Id: { in: itemIds } },
        data: { accessory3Id: null }
      });
    }

    await prisma.rpgItem.deleteMany({
      where: { guildId }
    });
    const { closeListingsOfDeletedItems } = await import('../economy/marketplaceService.js');
    await closeListingsOfDeletedItems(guildItems);

    // Les butins désignent leur objet par son nom. Inutile pour « tout réinitialiser », qui
    // supprime le bestiaire du serveur juste après.
    if (component === 'items') {
      const { syncDropReferences } = await import('./rpg/rpgBestiaryService.js');
      const { syncRecipeReferences } = await import('./rpg/rpgRecipeService.js');
      for (const item of guildItems) {
        await syncDropReferences(guildId, item.name, null);
        await syncRecipeReferences(guildId, item.name, null);
      }

      // Le palier de prix ne portait que sur ces objets : plus aucun ne le porte.
      await prisma.economyConfig.updateMany({
        where: { guildId },
        data: { shopDifficulty: 'NORMAL' }
      });
    }
  }

  if (component === 'guilds' || component === 'all') {
    await prisma.rpgGuild.deleteMany({
      where: { guildId }
    });
  }

  if (component === 'all') {
    // Les raids passés désignent leur boss par une relation mise à null : supprimer les
    // fiches ne suffirait pas à effacer l'historique, il faut le retirer explicitement.
    await prisma.rpgRaid.deleteMany({ where: { guildId } });
    await prisma.rpgRaidBoss.deleteMany({ where: { guildId } });
    // Les progressions suivent leur quête en cascade.
    await prisma.rpgQuest.deleteMany({ where: { guildId } });
    // Les espèces livrées reviennent d'elles-mêmes : elles vivent dans le code.
    await prisma.rpgFish.deleteMany({ where: { guildId } });
    await prisma.rpgFishBookReward.deleteMany({ where: { guildId } });
  }

  if (component === 'bestiary' || component === 'all') {
    // Créatures propres au serveur et copies personnalisées du bestiaire livré de base.
    // Les monstres globaux (guildId null) sont partagés : ils ne sont jamais touchés, et
    // supprimer les copies suffit à faire réapparaître les originaux.
    await prisma.rpgMonster.deleteMany({
      where: { guildId }
    });

    // Le bestiaire redevenant celui du catalogue, les paliers de difficulté qui
    // l'avaient réécrit ne décrivent plus rien : les laisser ferait repartir le
    // prochain réglage d'un palier que plus aucune fiche ne porte.
    // Inutile pour « tout réinitialiser », qui supprime la configuration.
    if (component === 'bestiary') {
      await prisma.economyConfig.updateMany({
        where: { guildId },
        data: { bossDifficulty: 'NORMAL', monsterDifficulty: 'NORMAL' }
      });
    }
  }

  // Les titres sont un catalogue du serveur, comme le bestiaire : ils ne partent qu'avec
  // leur propre remise à zéro ou la remise à zéro complète. Collections et titres portés
  // partent avec eux, et les créatures qui les offraient n'offrent plus rien.
  if (component === 'titles' || component === 'all') {
    await deleteAllGuildTitles(guildId);
  }

  if (component === 'profiles' || component === 'all') {
    await prisma.rpgInventoryItem.deleteMany({
      where: { profile: { guildId } }
    });
    await prisma.rpgProfile.deleteMany({
      where: { guildId }
    });
    const { closeListingsAfterReset } = await import('../economy/marketplaceService.js');
    await closeListingsAfterReset(guildId);
    restored = await restoreLevelUpCoins(guildId);
  }

  if (component === 'config' || component === 'all') {
    await getOrCreateEconomyConfig(guildId);
    if (keptDifficulty) {
      await prisma.economyConfig.update({ where: { guildId }, data: keptDifficulty });
    }
  }

  return { success: true, restored };
}

/** Verse un gain par incrément et renvoie le nouveau solde. `stake` : part qui n'est que la mise rendue. */
export async function creditBalance(profileId: string, amount: number, stake = 0): Promise<number> {
  if (amount <= 0) {
    const current = await prisma.rpgProfile.findUnique({ where: { id: profileId }, select: { balance: true } });
    return current?.balance ?? 0;
  }
  const updated = await withoutCoinGain(() => prisma.rpgProfile.update({
    where: { id: profileId },
    data: { balance: { increment: amount } },
    select: { balance: true },
  }), stake);
  return updated.balance;
}

/**
 * Supprime un objet de la boutique (Admin) en libérant au préalable les emplacements des
 * joueurs qui le portaient.
 *
 * `weaponId`/`armorId`/`accessoryId` sont de simples champs texte (pas de relation Prisma) :
 * la suppression de l'objet ne les nettoie jamais automatiquement, et un emplacement qui
 * pointe vers un objet inexistant fausserait ensuite l'affichage et la forge.
 */
export async function adminDeleteShopItem(guildId: string, itemId: string) {
  const item = await prisma.rpgItem.findUnique({ where: { id: itemId } });
  if (!item) throw new LocalizedError((locale) => m.eco_err_item_missing({}, { locale }));
  if (item.guildId !== guildId) {
    throw new LocalizedError((locale) => m.eco_err_delete_foreign_item({}, { locale }));
  }

  const equippedProfiles = await prisma.rpgProfile.findMany({
    where: { OR: ALL_EQUIPMENT_SLOTS.map((slot) => ({ [SLOT_ITEM_FIELD[slot]]: itemId })) },
    select: { id: true }
  });

  await prisma.$transaction([
    ...ALL_EQUIPMENT_SLOTS.map((slot) =>
      prisma.rpgProfile.updateMany({
        where: { [SLOT_ITEM_FIELD[slot]]: itemId },
        data: { [SLOT_ITEM_FIELD[slot]]: null },
      }),
    ),
    prisma.rpgItem.delete({ where: { id: itemId } })
  ]);

  const { closeListingsOfDeletedItems } = await import('../economy/marketplaceService.js');
  await closeListingsOfDeletedItems([item]).catch((err) => {
    logger.error('EconomyService', `Annonces du marché non fermées après la suppression de ${item.name}:`, err);
  });

  // Un butin désigne son objet par son nom : sans ce nettoyage, les monstres du serveur
  // continueraient d'annoncer un butin que plus rien ne peut verser. L'objet est deja
  // supprimé : un incident ici est journalisé, il ne rend pas la suppression fautive.
  const { syncDropReferences } = await import('./rpg/rpgBestiaryService.js');
  const cleanedMonsters = await syncDropReferences(guildId, item.name, null).catch((err) => {
    logger.error('EconomyService', `Butins non nettoyés après la suppression de ${item.name}:`, err);
    return 0;
  });

  // Même raison pour les recettes : un matériau supprimé les rendrait infabriquables sans
  // que rien ne l'explique au joueur.
  const { syncRecipeReferences } = await import('./rpg/rpgRecipeService.js');
  const cleanedRecipes = await syncRecipeReferences(guildId, item.name, null).catch((err) => {
    logger.error('EconomyService', `Recettes non nettoyées après la suppression de ${item.name}:`, err);
    return 0;
  });

  return { item, unequippedCount: equippedProfiles.length, cleanedMonsters, cleanedRecipes };
}

/**
 * Fait apparaître un objet dans l'inventaire d'un joueur. (Admin)
 */
export async function adminSpawnItem(guildId: string, userId: string, itemId: string, quantity: number) {
  if (quantity <= 0) throw new LocalizedError((locale) => m.eco_err_quantity_positive({}, { locale }));

  const profile = await getOrCreateRpgProfile(guildId, userId);
  const item = await prisma.rpgItem.findUnique({
    where: { id: itemId }
  });

  if (!item) throw new LocalizedError((locale) => m.eco_err_item_missing({}, { locale }));

  await prisma.$transaction((tx) => addInventoryQuantity(tx, profile.id, itemId, quantity));

  return {
    itemName: item.name,
    itemEmoji: item.emoji
  };
}

/**
 * Retire un objet de l'inventaire d'un joueur. (Admin)
 */
export async function adminRemoveItem(guildId: string, userId: string, itemId: string, quantity: number) {
  if (quantity <= 0) throw new LocalizedError((locale) => m.eco_err_quantity_positive({}, { locale }));

  const profile = await getOrCreateRpgProfile(guildId, userId);

  // Quantité relue sous verrou et retirée par décrément : l'ancienne réécriture d'une
  // quantité calculée à l'avance effaçait un achat fait par le joueur au même moment.
  return prisma.$transaction(async (tx) => {
    await lockRpgProfile(tx, profile.id);

    const inventoryEntry = await tx.rpgInventoryItem.findUnique({
      where: { rpgProfileId_itemId: { rpgProfileId: profile.id, itemId } },
      include: { item: true }
    });

    if (!inventoryEntry || inventoryEntry.quantity <= 0) {
      throw new LocalizedError((locale) => m.eco_err_target_not_owner({}, { locale }));
    }

    const actualRemoveQty = Math.min(inventoryEntry.quantity, quantity);
    const remainingQty = inventoryEntry.quantity - actualRemoveQty;

    // Les exemplaires ordinaires partent d'abord, puis les moins forgés : un administrateur
    // qui retire un objet n'efface la forge d'un joueur qu'en dernier recours.
    await takeInventoryQuantity(tx, profile.id, itemId, actualRemoveQty, { anyCopy: true });

    if (remainingQty <= 0) {
      // On libère aussi l'emplacement s'il y était porté. Les stats étant dérivées, il n'y a
      // aucun bonus à défaire - seulement la référence.
      const current = await tx.rpgProfile.findUniqueOrThrow({ where: { id: profile.id } });
      const holding = slotHoldingItem(current, itemId);
      if (holding) {
        await tx.rpgProfile.update({
          where: { id: profile.id },
          data: { [SLOT_ITEM_FIELD[holding]]: null }
        });
      }
    }

    return {
      itemName: inventoryEntry.item.name,
      itemEmoji: inventoryEntry.item.emoji,
      removedQuantity: actualRemoveQty,
      remainingQuantity: remainingQty
    };
  });
}
