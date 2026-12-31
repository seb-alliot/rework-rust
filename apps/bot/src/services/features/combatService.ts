import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';
import { loadSkillTreeEffects } from './rpg/rpgSkillTreeService.js';
import { loadActiveTitleBonuses } from './rpg/rpgTitleService.js';
import { getEffectiveStats, type EffectiveStats, type EquippedPiece, type Equipment, type PermanentBonuses, type StatItem } from './rpg/rpgStats.js';
import { loadGuildPerks } from './rpg/rpgGuildBuildingService.js';
import { NO_GUILD_PERKS } from './rpg/rpgGuildBuildings.js';
import { parseEnchants } from './rpg/rpgEnchantments.js';
import {
  equippedItemIds,
  itemIdInSlot,
  unlockedAccessorySlots,
  type SlottedProfile,
} from './rpg/rpgEquipment.js';

// ============================================================================
// TYPES
// ============================================================================

/** Profil minimal nécessaire au calcul des statistiques effectives. */
type EquippableProfile = SlottedProfile & {
  id: string;
  level: number;
  /** Guilde RPG du joueur, dont le village accorde des statistiques à tous ses membres. */
  rpgGuildId: string | null;
  /** Titre porté, dont les bonus s'ajoutent à ceux de l'arbre et du village. */
  activeTitleId?: string | null;
  attack: number;
  defense: number;
  speed: number;
  maxHealth: number;
  className: string | null;
};

/**
 * Charge l'équipement porté et en dérive les statistiques effectives.
 *
 * Deux allers-retours au maximum : un pour les trois objets, un pour les instances qui
 * portent leur progression (forge + enchantements). Une pièce sans instance n'a tout
 * simplement jamais été améliorée ni enchantée : elle vaut ses statistiques nues.
 */
export async function loadEffectiveStats(
  profile: EquippableProfile,
  /** Équipement déjà lu, ou en cours de lecture, par un appelant qui l'affiche aussi. */
  worn: Equipment | Promise<Equipment> = loadEquipment(profile),
): Promise<EffectiveStats> {
  const [equipment, tree, guildPerks, title] = await Promise.all([
    worn,
    loadSkillTreeEffects(profile.id),
    profile.rpgGuildId ? loadGuildPerks(profile.rpgGuildId) : Promise.resolve(NO_GUILD_PERKS),
    loadActiveTitleBonuses(profile.activeTitleId),
  ]);

  // L'arbre, le village et le titre nourrissent le même jeu de bonus permanents : les
  // additionner ici évite d'ouvrir un second paramètre dans `getEffectiveStats`, et
  // garantit qu'ils partagent bien les mêmes plafonds.
  const bonuses: PermanentBonuses = {
    ...tree.bonuses,
    attackFlat: tree.bonuses.attackFlat + guildPerks.attackFlat + title.attackFlat,
    defenseFlat: tree.bonuses.defenseFlat + guildPerks.defenseFlat + title.defenseFlat,
    speedFlat: tree.bonuses.speedFlat + title.speedFlat,
    maxHealthFlat: tree.bonuses.maxHealthFlat + guildPerks.maxHealthFlat + title.maxHealthFlat,
    critChance: tree.bonuses.critChance + title.critChance,
  };

  return getEffectiveStats(profile, equipment, bonuses);
}

/**
 * Équipement porté, chaque pièce accompagnée de la progression de l'exemplaire possédé.
 * Exporté parce que le panneau en a besoin pour afficher forge et enchantements sur la fiche.
 */
export async function loadEquipment(profile: EquippableProfile): Promise<Equipment> {
  const ids = equippedItemIds(profile);

  // Les emplacements ouverts restent décrits même vides : la fiche et l'inventaire
  // s'appuient sur la longueur du tableau pour savoir combien en montrer.
  const openAccessorySlots = unlockedAccessorySlots(profile.level);

  if (ids.length === 0) {
    return { weapon: null, armor: null, accessories: openAccessorySlots.map(() => null) };
  }

  const [items, instances] = await Promise.all([
    prisma.rpgItem.findMany({ where: { id: { in: ids } } }),
    // Seul l'exemplaire porté compte : les exemplaires forgés restés dans le sac n'apportent rien.
    prisma.rpgItemInstance.findMany({ where: { rpgProfileId: profile.id, itemId: { in: ids }, equipped: true } }),
  ]);

  const itemById = new Map<string, StatItem>(items.map((item) => [item.id, item]));
  const instanceByItemId = new Map(instances.map((instance) => [instance.itemId, instance]));

  const piece = (itemId: string | null): EquippedPiece | null => {
    if (!itemId) return null;
    const item = itemById.get(itemId);
    if (!item) return null;
    const instance = instanceByItemId.get(itemId);
    return {
      ...item,
      upgrade: instance?.upgrade ?? 0,
      enchants: parseEnchants(instance?.enchants),
    };
  };

  return {
    weapon: piece(profile.weaponId),
    armor: piece(profile.armorId),
    accessories: openAccessorySlots.map((slot) => piece(itemIdInSlot(profile, slot))),
  };
}

// ============================================================================
// SEED DEFAULT MONSTERS
// ============================================================================

// Le bestiaire par défaut est global (guildId: null) : une seule exécution par process
// suffit. Sans mémoïsation, chaque combat / ouverture du bestiaire déclenchait un COUNT(*).
let seedMonstersPromise: Promise<void> | null = null;

export function seedDefaultMonsters(): Promise<void> {
  seedMonstersPromise ??= runSeedDefaultMonsters().catch((err) => {
    seedMonstersPromise = null;
    throw err;
  });
  return seedMonstersPromise;
}

async function runSeedDefaultMonsters(): Promise<void> {
  const count = await prisma.rpgMonster.count({ where: { guildId: null } });
  if (count > 0) return;

  logger.info('CombatService', 'Seeding default RPG monsters...');

  await prisma.rpgMonster.createMany({
    data: [
      // ─── Tier 1 (Niveau 1-5) ───
      { name: 'Slime', description: 'Une créature gélatineuse qui traîne dans les prairies.', emoji: '🟢', level: 1, health: 30, attack: 5, defense: 2, speed: 3, xpReward: 10, coinReward: 5, drops: JSON.stringify([{ itemName: 'Gelée de Slime', emoji: '🧪', chance: 0.3 }]) },
      { name: 'Rat Géant', description: 'Un rongeur de taille anormale qui rôde dans les égouts.', emoji: '🐀', level: 1, health: 25, attack: 7, defense: 3, speed: 8, xpReward: 12, coinReward: 8, drops: JSON.stringify([{ itemName: 'Queue de Rat', emoji: '🪶', chance: 0.25 }]) },
      { name: 'Gobelin', description: 'Un petit humanoïde vert et rusé armé d\'un couteau rouillé.', emoji: '👺', level: 2, health: 40, attack: 9, defense: 4, speed: 6, xpReward: 18, coinReward: 12, drops: JSON.stringify([{ itemName: 'Dent de Gobelin', emoji: '🦷', chance: 0.2 }]) },
      { name: 'Loup Sauvage', description: 'Un prédateur féroce aux yeux luisants qui chasse en meute.', emoji: '🐺', level: 3, health: 45, attack: 12, defense: 5, speed: 10, xpReward: 22, coinReward: 15, drops: JSON.stringify([{ itemName: 'Fourrure de Loup', emoji: '🧶', chance: 0.3 }]) },

      // ─── Tier 2 (Niveau 5-10) ───
      { name: 'Squelette Guerrier', description: 'Les os d\'un ancien soldat animés par une magie sombre.', emoji: '💀', level: 5, health: 60, attack: 15, defense: 8, speed: 7, xpReward: 30, coinReward: 20, drops: JSON.stringify([{ itemName: 'Os Enchanté', emoji: '🦴', chance: 0.2 }]) },
      { name: 'Bandit de Grand Chemin', description: 'Un voleur aguerri qui attaque les voyageurs imprudents.', emoji: '🥷', level: 5, health: 55, attack: 14, defense: 7, speed: 12, xpReward: 28, coinReward: 25, drops: JSON.stringify([{ itemName: 'Bourse Volée', emoji: '💰', chance: 0.35, coinBonus: 30 }]) },
      { name: 'Araignée Géante', description: 'Une arachnide de la taille d\'un cheval, tissant des toiles mortelles.', emoji: '🕷️', level: 6, health: 65, attack: 16, defense: 6, speed: 9, xpReward: 32, coinReward: 18, drops: JSON.stringify([{ itemName: 'Soie d\'Araignée', emoji: '🕸️', chance: 0.3 }]) },
      { name: 'Troll des Marais', description: 'Une créature massive et répugnante à la régénération redoutable.', emoji: '🧌', level: 8, health: 90, attack: 18, defense: 12, speed: 4, xpReward: 40, coinReward: 30, drops: JSON.stringify([{ itemName: 'Mousse de Troll', emoji: '🌿', chance: 0.2 }]) },

      // ─── Tier 3 (Niveau 10-20) ───
      { name: 'Chevalier Noir', description: 'Un chevalier déchu dont l\'armure est imprégnée de malédictions.', emoji: '⚔️', level: 10, health: 120, attack: 25, defense: 20, speed: 10, xpReward: 60, coinReward: 50, drops: JSON.stringify([{ itemName: 'Fragment d\'Armure Maudite', emoji: '🛡️', chance: 0.15 }]) },
      { name: 'Dragon Mineur', description: 'Un jeune dragon cracheur de feu, déjà dangereux malgré sa taille.', emoji: '🐉', level: 12, health: 140, attack: 28, defense: 18, speed: 15, xpReward: 75, coinReward: 60, drops: JSON.stringify([{ itemName: 'Écaille de Dragon', emoji: '✨', chance: 0.12 }]) },
      { name: 'Liche', description: 'Un sorcier mort-vivant dont le pouvoir nécromantique est terrifiant.', emoji: '☠️', level: 15, health: 110, attack: 32, defense: 15, speed: 12, xpReward: 85, coinReward: 70, drops: JSON.stringify([{ itemName: 'Phylactère Brisé', emoji: '💎', chance: 0.1 }]) },

      // ─── Tier 4 (Niveau 20+) ───
      { name: 'Démon Infernal', description: 'Une entité des profondeurs, incarnation de la destruction pure.', emoji: '👿', level: 20, health: 200, attack: 40, defense: 25, speed: 18, xpReward: 120, coinReward: 100, drops: JSON.stringify([{ itemName: 'Corne Démoniaque', emoji: '🔥', chance: 0.08 }]) },
      { name: 'Golem d\'Obsidienne', description: 'Un colosse de roche volcanique, quasi indestructible.', emoji: '🗿', level: 22, health: 250, attack: 35, defense: 40, speed: 5, xpReward: 130, coinReward: 110, drops: JSON.stringify([{ itemName: 'Cœur d\'Obsidienne', emoji: '🖤', chance: 0.07 }]) },

      // ─── BOSS ───
      { name: 'Roi Gobelin', description: 'Le souverain autoproclamé de la horde gobeline, entouré de ses gardes.', emoji: '👑', level: 5, health: 150, attack: 20, defense: 12, speed: 8, xpReward: 100, coinReward: 80, drops: JSON.stringify([{ itemName: 'Couronne du Roi Gobelin', emoji: '👑', chance: 0.5 }]), isBoss: true, bossRespawnHours: 1 },
      { name: 'Hydre des Marais', description: 'Une bête à trois têtes venimeuses, terreur des marécages.', emoji: '🐍', level: 10, health: 300, attack: 30, defense: 18, speed: 10, xpReward: 200, coinReward: 150, drops: JSON.stringify([{ itemName: 'Croc d\'Hydre', emoji: '🐍', chance: 0.4 }]), isBoss: true, bossRespawnHours: 2 },
      { name: 'Dragon Ancien', description: 'Le plus ancien des dragons, dont le souffle réduit les montagnes en cendres.', emoji: '🐲', level: 18, health: 500, attack: 45, defense: 30, speed: 20, xpReward: 400, coinReward: 300, drops: JSON.stringify([{ itemName: 'Cœur de Dragon', emoji: '❤️‍🔥', chance: 0.3 }]), isBoss: true, bossRespawnHours: 4 },
      { name: 'Seigneur des Ombres', description: 'L\'entité suprême des ténèbres, boss ultime du monde de Kotbo.', emoji: '🌑', level: 25, health: 800, attack: 55, defense: 35, speed: 25, xpReward: 700, coinReward: 500, drops: JSON.stringify([{ itemName: 'Orbe des Ombres', emoji: '🌑', chance: 0.2 }]), isBoss: true, bossRespawnHours: 8 },
    ]
  });
}

// ============================================================================
// FIND MONSTERS
// ============================================================================

export async function listDiscoveredMonsters(guildId: string, userId: string) {
  const battles = await prisma.rpgBattle.findMany({
    where: { guildId, userId },
    select: { monsterId: true },
    distinct: ['monsterId']
  });

  const monsterIds = battles.map(b => b.monsterId);
  if (monsterIds.length === 0) return [];

  return prisma.rpgMonster.findMany({
    where: { id: { in: monsterIds } },
    orderBy: { level: 'asc' }
  });
}
