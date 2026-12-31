/**
 * Règles de la Tour : formules, catalogue et bornes de réglage. Aucun accès base.
 *
 * La Tour est un mode roguelite dont les statistiques sont indépendantes du RPG. Ce qu'un
 * joueur y apporte de son profil passe par une compression logarithmique plafonnée : un
 * personnage cent fois plus fort n'y entre qu'avec quelques dizaines de pourcents de plus,
 * et la croissance exponentielle des monstres ne lui laisse que quelques étages d'avance.
 */

import type { SkillEffect } from './rpgClasses.js';
import { TOWER_HEATS, type TowerHeat, type TowerRelicPerk } from './rpgTowerContent.js';
import {
  TOWER_FLOOR_MODIFIERS,
  TOWER_FLOORS_AFTER,
  TOWER_OFFER_KINDS,
  type TowerFloorModifier,
  type TowerFloorsAfter,
  type TowerOfferKind,
} from './rpgTowerMap.js';
import { SeededRng as TowerRng } from '../../../utils/seededRng.js';

export { TowerRng };

// ─────────────────────────────────────────────────────────────
// Réglages
// ─────────────────────────────────────────────────────────────

export const TOWER_ENTRY_MODES = ['COMPRESSED', 'RESET'] as const;
export type TowerEntryMode = (typeof TOWER_ENTRY_MODES)[number];

export type TowerSettings = {
  enabled: boolean;
  name: string;
  emoji: string;
  description: string;
  entryMode: TowerEntryMode;
  inheritCapPercent: number;
  titleCapPercent: number;
  floorGrowthPercent: number;
  bossEvery: number;
  blessingEvery: number;
  maxBlessings: number;
  shardsPerFloor: number;
  /** Éclats en plus pour chaque salle résolue ; 0 pour ne récompenser que l'étage gravi. */
  shardsPerRoom: number;
  deathShardPercent: number;
  /** Part des éclats gardée en quittant hors palier sûr (juste après un boss, tout est gardé). */
  leaveShardPercent: number;
  weeklyShardCap: number;
  idleTimeoutMinutes: number;
  currencyName: string;
  currencyEmoji: string;
  upgrades: TowerUpgradeDef[];
  merchant: TowerMerchantSettings;
  /** Après le dernier étage dessiné : étages générés ou retour au premier. */
  floorsAfter: TowerFloorsAfter;
  /** Brouillard de guerre sur les étages générés ; les étages dessinés ont chacun le leur. */
  generatedFog: boolean;
  /** Ascension du jour : même graine pour tous, stats égales, une tentative par jour. */
  dailyEnabled: boolean;
  /** Salon où annoncer les records de la saison ; `null` pour ne rien annoncer. */
  announceChannelId: string | null;
  /** Prix en éclats d'une compétence du RPG, achetée pour une seule ascension. */
  skillPrice: number;
};

export const TOWER_DEFAULTS: TowerSettings = {
  enabled: false,
  name: 'La Tour',
  // Vide : le panneau pose alors l'icône de la Tour du bot plutôt qu'un emoji Unicode.
  emoji: '',
  description: '',
  entryMode: 'COMPRESSED',
  inheritCapPercent: 50,
  titleCapPercent: 30,
  floorGrowthPercent: 8,
  bossEvery: 10,
  blessingEvery: 5,
  maxBlessings: 6,
  shardsPerFloor: 10,
  shardsPerRoom: 0,
  deathShardPercent: 50,
  leaveShardPercent: 80,
  weeklyShardCap: 0,
  idleTimeoutMinutes: 30,
  currencyName: 'Éclats de Tour',
  currencyEmoji: '',
  upgrades: defaultTowerUpgrades(),
  merchant: defaultTowerMerchant(),
  floorsAfter: 'GENERATE',
  generatedFog: true,
  // À activer au dashboard : un classement quotidien n'a de sens que si le serveur le veut.
  dailyEnabled: false,
  announceChannelId: null,
  skillPrice: 10,
};

export const TOWER_RANGES = {
  inheritCapPercent: { min: 0, max: 300 },
  titleCapPercent: { min: 0, max: 200 },
  floorGrowthPercent: { min: 1, max: 30 },
  bossEvery: { min: 0, max: 50 },
  blessingEvery: { min: 0, max: 20 },
  maxBlessings: { min: 1, max: 12 },
  shardsPerFloor: { min: 0, max: 1000 },
  shardsPerRoom: { min: 0, max: 1000 },
  deathShardPercent: { min: 0, max: 100 },
  leaveShardPercent: { min: 0, max: 100 },
  weeklyShardCap: { min: 0, max: 1_000_000 },
  idleTimeoutMinutes: { min: 5, max: 1440 },
  skillPrice: { min: 0, max: 1000 },
} as const;

export const TOWER_NAME_MAX = 50;
export const TOWER_DESCRIPTION_MAX = 300;
export const TOWER_CURRENCY_NAME_MAX = 30;

function clampInt(value: unknown, range: { min: number; max: number }, fallback: number): number {
  const parsed = typeof value === 'number' ? value : Number(value);
  if (!Number.isFinite(parsed)) return fallback;
  return Math.min(range.max, Math.max(range.min, Math.trunc(parsed)));
}

function text(value: unknown): string {
  return typeof value === 'string' ? value.trim() : '';
}

export type TowerNormalizeResult<T> = { ok: true; value: T } | { ok: false; error: string };

export function normalizeTowerSettings(input: Record<string, unknown>): TowerNormalizeResult<TowerSettings> {
  const name = text(input.name) || TOWER_DEFAULTS.name;
  if (name.length > TOWER_NAME_MAX) return { ok: false, error: `Le nom ne peut pas dépasser ${TOWER_NAME_MAX} caractères.` };
  const description = text(input.description);
  if (description.length > TOWER_DESCRIPTION_MAX) {
    return { ok: false, error: `La description ne peut pas dépasser ${TOWER_DESCRIPTION_MAX} caractères.` };
  }
  const currencyName = text(input.currencyName) || TOWER_DEFAULTS.currencyName;
  if (currencyName.length > TOWER_CURRENCY_NAME_MAX) {
    return { ok: false, error: `Le nom de la monnaie ne peut pas dépasser ${TOWER_CURRENCY_NAME_MAX} caractères.` };
  }
  const entryMode = TOWER_ENTRY_MODES.includes(input.entryMode as TowerEntryMode)
    ? (input.entryMode as TowerEntryMode)
    : TOWER_DEFAULTS.entryMode;

  const int = (key: keyof typeof TOWER_RANGES) => clampInt(input[key], TOWER_RANGES[key], TOWER_DEFAULTS[key]);
  const upgrades = normalizeTowerUpgrades(input.upgrades ?? []);
  if (!upgrades.ok) return upgrades;

  return {
    ok: true,
    value: {
      enabled: input.enabled === true,
      name,
      emoji: text(input.emoji),
      description,
      entryMode,
      inheritCapPercent: int('inheritCapPercent'),
      titleCapPercent: int('titleCapPercent'),
      floorGrowthPercent: int('floorGrowthPercent'),
      bossEvery: int('bossEvery'),
      blessingEvery: int('blessingEvery'),
      maxBlessings: int('maxBlessings'),
      shardsPerFloor: int('shardsPerFloor'),
      shardsPerRoom: int('shardsPerRoom'),
      deathShardPercent: int('deathShardPercent'),
      leaveShardPercent: int('leaveShardPercent'),
      weeklyShardCap: int('weeklyShardCap'),
      idleTimeoutMinutes: int('idleTimeoutMinutes'),
      currencyName,
      currencyEmoji: text(input.currencyEmoji),
      upgrades: input.upgrades === undefined || input.upgrades === null ? defaultTowerUpgrades() : upgrades.value,
      merchant: normalizeTowerMerchant(input.merchant),
      floorsAfter: TOWER_FLOORS_AFTER.includes(input.floorsAfter as TowerFloorsAfter)
        ? (input.floorsAfter as TowerFloorsAfter)
        : TOWER_DEFAULTS.floorsAfter,
      generatedFog: input.generatedFog !== false,
      dailyEnabled: input.dailyEnabled === true,
      announceChannelId: /^\d{15,25}$/.test(text(input.announceChannelId)) ? text(input.announceChannelId) : null,
      skillPrice: int('skillPrice'),
    },
  };
}

// ─────────────────────────────────────────────────────────────
// Récompenses
// ─────────────────────────────────────────────────────────────

export const TOWER_REWARD_KINDS = ['SHOP', 'MILESTONE'] as const;
export type TowerRewardKind = (typeof TOWER_REWARD_KINDS)[number];
export const TOWER_REWARDS_PER_GUILD_MAX = 40;
export const TOWER_REWARD_PRICE_RANGE = { min: 1, max: 1_000_000 } as const;
export const TOWER_REWARD_FLOOR_RANGE = { min: 1, max: 1000 } as const;
export const TOWER_REWARD_COINS_RANGE = { min: 0, max: 1_000_000 } as const;

/**
 * Statistiques du profil RPG qu'une récompense peut monter : des points à répartir, une stat
 * choisie par l'administrateur, ou une stat tirée au hasard à chaque versement.
 */
export const TOWER_REWARD_STATS = ['POINTS', 'ATTACK', 'DEFENSE', 'SPEED', 'HEALTH', 'RANDOM'] as const;
export type TowerRewardStat = (typeof TOWER_REWARD_STATS)[number];
/** Points de statistique par versement : de quoi récompenser sans remplacer la montée de niveau. */
export const TOWER_REWARD_STAT_RANGE = { min: 1, max: 100 } as const;
/** Énergie max ajoutée par versement : le plafond est celui du bonus d'un joueur. */
export const TOWER_REWARD_MAX_ENERGY_RANGE = { min: 0, max: 2_000_000 } as const;
/** Bons de reconversion par versement : chacun paie un changement de classe. */
export const TOWER_REWARD_RECLASS_VOUCHERS_RANGE = { min: 0, max: 10 } as const;
/** Achats au plus par joueur d'un article répétable (0 : sans limite). */
export const TOWER_REWARD_MAX_PURCHASES_RANGE = { min: 0, max: 10_000 } as const;

/** Remise à zéro de la limite d'achats d'un article : jamais, à minuit, ou le lundi. */
export const TOWER_REWARD_LIMIT_PERIODS = ['NEVER', 'DAILY', 'WEEKLY'] as const;
export type TowerRewardLimitPeriod = (typeof TOWER_REWARD_LIMIT_PERIODS)[number];

export type NormalizedTowerReward = {
  kind: TowerRewardKind;
  name: string;
  description: string;
  emoji: string;
  price: number;
  floor: number;
  repeatable: boolean;
  titleId: string | null;
  roleId: string | null;
  coins: number;
  xp: number;
  clanPoints: number;
  itemName: string | null;
  shards: number;
  stat: TowerRewardStat | null;
  statAmount: number;
  maxEnergy: number;
  reclassVouchers: number;
  maxPurchases: number;
  limitPeriod: TowerRewardLimitPeriod;
  enabled: boolean;
};

export function normalizeTowerReward(input: Record<string, unknown>): TowerNormalizeResult<NormalizedTowerReward> {
  const kind = TOWER_REWARD_KINDS.includes(input.kind as TowerRewardKind) ? (input.kind as TowerRewardKind) : null;
  if (!kind) return { ok: false, error: 'Type de récompense invalide.' };
  const name = text(input.name);
  if (!name) return { ok: false, error: 'Le nom de la récompense est obligatoire.' };
  if (name.length > TOWER_NAME_MAX) return { ok: false, error: `Le nom ne peut pas dépasser ${TOWER_NAME_MAX} caractères.` };
  const description = text(input.description);
  if (description.length > TOWER_DESCRIPTION_MAX) {
    return { ok: false, error: `La description ne peut pas dépasser ${TOWER_DESCRIPTION_MAX} caractères.` };
  }

  const value: NormalizedTowerReward = {
    kind,
    name,
    description,
    emoji: text(input.emoji),
    price: kind === 'SHOP' ? clampInt(input.price, TOWER_REWARD_PRICE_RANGE, 100) : 0,
    floor: kind === 'MILESTONE' ? clampInt(input.floor, TOWER_REWARD_FLOOR_RANGE, 10) : 0,
    // Un palier ne se verse qu'une fois : le rendre répétable n'aurait aucun sens.
    repeatable: kind === 'SHOP' && input.repeatable === true,
    titleId: text(input.titleId) || null,
    roleId: text(input.roleId) || null,
    coins: clampInt(input.coins, TOWER_REWARD_COINS_RANGE, 0),
    xp: clampInt(input.xp, TOWER_REWARD_COINS_RANGE, 0),
    clanPoints: clampInt(input.clanPoints, TOWER_REWARD_COINS_RANGE, 0),
    itemName: text(input.itemName) || null,
    shards: kind === 'MILESTONE' ? clampInt(input.shards, TOWER_REWARD_COINS_RANGE, 0) : 0,
    stat: null,
    statAmount: 0,
    maxEnergy: clampInt(input.maxEnergy, TOWER_REWARD_MAX_ENERGY_RANGE, 0),
    reclassVouchers: clampInt(input.reclassVouchers, TOWER_REWARD_RECLASS_VOUCHERS_RANGE, 0),
    maxPurchases: 0,
    limitPeriod: 'NEVER',
    enabled: input.enabled !== false,
  };

  const stat = text(input.stat);
  if (stat) {
    if (!TOWER_REWARD_STATS.includes(stat as TowerRewardStat)) return { ok: false, error: 'Statistique de récompense invalide.' };
    value.stat = stat as TowerRewardStat;
    value.statAmount = clampInt(input.statAmount, TOWER_REWARD_STAT_RANGE, TOWER_REWARD_STAT_RANGE.min);
  }
  // Un article unique ne s'achète déjà qu'une fois ; un palier ne se verse qu'une fois.
  if (value.repeatable) value.maxPurchases = clampInt(input.maxPurchases, TOWER_REWARD_MAX_PURCHASES_RANGE, 0);
  // Sans limite, rien à remettre à zéro.
  if (value.maxPurchases > 0 && TOWER_REWARD_LIMIT_PERIODS.includes(input.limitPeriod as TowerRewardLimitPeriod)) {
    value.limitPeriod = input.limitPeriod as TowerRewardLimitPeriod;
  }

  const grantsSomething = value.titleId || value.roleId || value.itemName || value.stat || value.maxEnergy > 0 || value.reclassVouchers > 0
    || value.coins > 0 || value.xp > 0 || value.clanPoints > 0 || value.shards > 0;
  if (!grantsSomething) {
    return { ok: false, error: 'Une récompense doit accorder au moins un titre, un rôle, un objet, des statistiques, de l\'énergie max, des bons de reconversion, des pièces, de l\'XP, des points de clan ou des éclats.' };
  }
  // Un rôle ou un titre ne se possède qu'une fois : le racheter viderait le solde pour rien.
  if (value.repeatable && (value.titleId || value.roleId)) {
    return { ok: false, error: 'Un article qui donne un titre ou un rôle ne peut pas être répétable.' };
  }
  return { ok: true, value };
}

// ─────────────────────────────────────────────────────────────
// Aléatoire reproductible
// ─────────────────────────────────────────────────────────────

/**
 * Jour de l'ascension du jour, « 2026-09-28 », dans le fuseau du serveur : elle change à
 * minuit pour ses joueurs, comme la Tour de clan, et non à minuit UTC.
 */
export function towerDayKey(date: Date, timeZone = 'UTC'): string {
  try {
    return new Intl.DateTimeFormat('en-CA', { timeZone, year: 'numeric', month: '2-digit', day: '2-digit' }).format(date);
  } catch {
    return date.toISOString().slice(0, 10);
  }
}

/** Graine de l'ascension du jour, la même pour tout le serveur pendant la journée (FNV-1a). */
export function towerDailySeed(guildId: string, dayKey: string): number {
  let hash = 0x811c9dc5;
  for (const char of `${guildId}:${dayKey}`) {
    hash ^= char.charCodeAt(0);
    hash = Math.imul(hash, 0x01000193);
  }
  return hash | 0;
}

/**
 * Défi du jour : une ambiance sur tous les étages et une malédiction, les mêmes pour tout le
 * serveur ce jour-là. Tirés de la graine du jour, sans réglage : le serveur ne fait qu'activer
 * ou non le défi.
 */
export type TowerDailyChallenge = { modifier: Exclude<TowerFloorModifier, 'NONE'>; heat: TowerHeat };

export function towerDailyChallenge(guildId: string, dayKey: string): TowerDailyChallenge {
  const seed = towerDailySeed(guildId, `défi:${dayKey}`) >>> 0;
  const modifiers = TOWER_FLOOR_MODIFIERS.filter((modifier): modifier is TowerDailyChallenge['modifier'] => modifier !== 'NONE');
  return {
    modifier: modifiers[seed % modifiers.length],
    heat: TOWER_HEATS[Math.floor(seed / modifiers.length) % TOWER_HEATS.length],
  };
}

/** Éclats du podium du défi, du premier au troisième, versés le lendemain. */
export const TOWER_DAILY_PODIUM_SHARDS = [60, 40, 25] as const;
// ─────────────────────────────────────────────────────────────
// Statistiques d'entrée
// ─────────────────────────────────────────────────────────────

export type TowerCoreStats = {
  attack: number;
  defense: number;
  speed: number;
  maxHealth: number;
  critChance: number;
  armorPiercing: number;
  damageReduction: number;
  lifesteal: number;
  thorns: number;
};

// ─────────────────────────────────────────────────────────────
// Étages et monstres
// ─────────────────────────────────────────────────────────────

export const TOWER_DOORS = ['COMBAT', 'ELITE', 'TREASURE', 'CAMPFIRE', 'MERCHANT', 'EVENT', 'BOSS'] as const;
export type TowerDoor = (typeof TOWER_DOORS)[number];
export type TowerEncounterKind = 'COMBAT' | 'ELITE' | 'BOSS';

// ─────────────────────────────────────────────────────────────
// Équipement de la Tour
// ─────────────────────────────────────────────────────────────

export const TOWER_GEAR_SLOTS = ['weapon', 'armor', 'relic'] as const;
export type TowerGearSlot = (typeof TOWER_GEAR_SLOTS)[number];
export const TOWER_RARITIES = ['COMMON', 'UNCOMMON', 'RARE', 'EPIC', 'LEGENDARY'] as const;
export type TowerRarity = (typeof TOWER_RARITIES)[number];

export type TowerGear = {
  slot: TowerGearSlot;
  name: string;
  emoji: string;
  rarity: TowerRarity;
  attack: number;
  defense: number;
  speed: number;
  maxHealth: number;
  critChance: number;
  lifesteal: number;
  thorns: number;
  armorPiercing: number;
  /** Effet unique d'une relique. */
  perk?: TowerRelicPerk;
};

export type TowerGearSet = Record<TowerGearSlot, TowerGear | null>;
// ─────────────────────────────────────────────────────────────
// Bénédictions
// ─────────────────────────────────────────────────────────────

export type TowerBlessingEffect = {
  attackPercent?: number;
  defensePercent?: number;
  speedPercent?: number;
  maxHealthPercent?: number;
  critChance?: number;
  lifesteal?: number;
  thorns?: number;
  damageReduction?: number;
  armorPiercing?: number;
  /** Soin après chaque victoire, en part des PV maximum. */
  healAfterCombat?: number;
  goldPercent?: number;
  /** Tours retirés à la recharge des compétences, jamais sous 1. */
  cooldownReduction?: number;
};

export type TowerBlessing = {
  id: string;
  /** Clé d'icône du bot (`rpgIcons.icon`). */
  icon: string;
  name: string;
  description: string;
  maxRank: number;
  /** Effet d'UN rang : les rangs s'additionnent. */
  perRank: TowerBlessingEffect;
};

export const TOWER_BLESSINGS: TowerBlessing[] = [
  { id: 'might', icon: 'rpgAtk', name: 'Puissance', description: '+12 % d\'attaque par rang', maxRank: 3, perRank: { attackPercent: 0.12 } },
  { id: 'bulwark', icon: 'rpgDef', name: 'Rempart', description: '+12 % de défense par rang', maxRank: 3, perRank: { defensePercent: 0.12 } },
  { id: 'vitality', icon: 'rpgHp', name: 'Vitalité', description: '+15 % de PV max par rang', maxRank: 3, perRank: { maxHealthPercent: 0.15 } },
  { id: 'swift', icon: 'rpgSpd', name: 'Célérité', description: '+12 % de vitesse par rang', maxRank: 3, perRank: { speedPercent: 0.12 } },
  { id: 'keen', icon: 'rpgCrit', name: 'Œil vif', description: '+5 % de coups critiques par rang', maxRank: 3, perRank: { critChance: 0.05 } },
  { id: 'leech', icon: 'rpgPotion', name: 'Sangsue', description: '+5 % de vol de vie par rang', maxRank: 3, perRank: { lifesteal: 0.05 } },
  { id: 'thorns', icon: 'shield', name: 'Ronces', description: '+10 % de dégâts renvoyés par rang', maxRank: 3, perRank: { thorns: 0.1 } },
  { id: 'stoneskin', icon: 'rpgArmor', name: 'Peau de pierre', description: '-5 % de dégâts subis par rang', maxRank: 3, perRank: { damageReduction: 0.05 } },
  { id: 'piercing', icon: 'rpgSword', name: 'Perce-armure', description: '+10 % de défense ignorée par rang', maxRank: 3, perRank: { armorPiercing: 0.1 } },
  { id: 'second_wind', icon: 'rpgRest', name: 'Second souffle', description: 'Rend 8 % des PV après chaque victoire, par rang', maxRank: 3, perRank: { healAfterCombat: 0.08 } },
  { id: 'greed', icon: 'coins', name: 'Avarice', description: '+25 % d\'or par rang', maxRank: 2, perRank: { goldPercent: 0.25 } },
  { id: 'focus', icon: 'rpgEnergy', name: 'Concentration', description: 'Recharge des compétences réduite d\'un tour', maxRank: 1, perRank: { cooldownReduction: 1 } },
];

// ─────────────────────────────────────────────────────────────
// Marchand
// ─────────────────────────────────────────────────────────────

export type TowerOffer =
  | { kind: 'POTION'; price: number; sold: boolean }
  | { kind: 'HEAL'; price: number; sold: boolean }
  | { kind: 'GEAR'; price: number; sold: boolean; gear: TowerGear };

/**
 * Réglages du marchand : prix de base, hausse par étage et puissance des soins. Les potions
 * trouvées ou achetées soignent toutes de `potionHealPercent`.
 */
export type TowerMerchantSettings = {
  /** Articles du marchand en mode aléatoire ; une salle de carte choisit les siens. */
  offers: TowerOfferKind[];
  potionPrice: number;
  potionPricePerFloor: number;
  healPrice: number;
  healPricePerFloor: number;
  healPercent: number;
  gearPrice: number;
  gearPricePerFloor: number;
  potionHealPercent: number;
};

/** Fonction plutôt que constante : `TOWER_DEFAULTS`, plus haut dans le module, en a besoin à l'initialisation. */
export function defaultTowerMerchant(): TowerMerchantSettings {
  return {
    offers: [...TOWER_OFFER_KINDS],
    potionPrice: 20,
    potionPricePerFloor: 2,
    healPrice: 25,
    healPricePerFloor: 3,
    healPercent: 40,
    gearPrice: 40,
    gearPricePerFloor: 5,
    potionHealPercent: 35,
  };
}

export const TOWER_MERCHANT_DEFAULTS: TowerMerchantSettings = defaultTowerMerchant();

export const TOWER_MERCHANT_RANGES = {
  potionPrice: { min: 1, max: 100_000 },
  potionPricePerFloor: { min: 0, max: 10_000 },
  healPrice: { min: 1, max: 100_000 },
  healPricePerFloor: { min: 0, max: 10_000 },
  healPercent: { min: 5, max: 100 },
  gearPrice: { min: 1, max: 100_000 },
  gearPricePerFloor: { min: 0, max: 10_000 },
  potionHealPercent: { min: 5, max: 100 },
} as const;

export function normalizeTowerMerchant(input: unknown): TowerMerchantSettings {
  const raw = input && typeof input === 'object' ? (input as Record<string, unknown>) : {};
  const int = (key: keyof typeof TOWER_MERCHANT_RANGES) => clampInt(raw[key], TOWER_MERCHANT_RANGES[key], TOWER_MERCHANT_DEFAULTS[key]);
  const offers = Array.isArray(raw.offers)
    ? TOWER_OFFER_KINDS.filter((kind) => (raw.offers as unknown[]).includes(kind))
    : [...TOWER_MERCHANT_DEFAULTS.offers];
  return {
    // Un marchand sans rien à vendre ne serait qu'une porte perdue.
    offers: offers.length > 0 ? offers : [...TOWER_MERCHANT_DEFAULTS.offers],
    potionPrice: int('potionPrice'),
    potionPricePerFloor: int('potionPricePerFloor'),
    healPrice: int('healPrice'),
    healPricePerFloor: int('healPricePerFloor'),
    healPercent: int('healPercent'),
    gearPrice: int('gearPrice'),
    gearPricePerFloor: int('gearPricePerFloor'),
    potionHealPercent: int('potionHealPercent'),
  };
}

// ─────────────────────────────────────────────────────────────
// Compétences
// ─────────────────────────────────────────────────────────────

/** Compétence du RPG figée à l'entrée : un changement de classe en cours de partie n'y touche pas. */
export type TowerSkill = {
  id: string;
  name: string;
  emoji: string;
  cooldownTurns: number;
  effect: SkillEffect;
  /** Palier dans l'arbre (1 à 4), qui fixe son prix d'achat ; absent des parties d'avant. */
  tier?: number;
};

// ─────────────────────────────────────────────────────────────
// Éclats et améliorations
// ─────────────────────────────────────────────────────────────

/**
 * Améliorations permanentes achetées avec des éclats, réglées par serveur. Le profil garde
 * le niveau acheté de chaque amélioration sous son `id` : renommer ou réévaluer une
 * amélioration garde les niveaux, la supprimer les rend inertes.
 */
export const TOWER_UPGRADE_EFFECTS = ['POTION', 'HEALTH', 'ATTACK', 'DEFENSE', 'SPEED', 'CRIT', 'GOLD', 'FORTUNE'] as const;
export type TowerUpgradeEffect = (typeof TOWER_UPGRADE_EFFECTS)[number];

export type TowerUpgradeDef = {
  id: string;
  enabled: boolean;
  /** Vide : le panneau affiche le nom de l'effet dans la langue du joueur. */
  name: string;
  emoji: string;
  description: string;
  effect: TowerUpgradeEffect;
  /**
   * Gain d'un niveau : potions de départ (POTION), pourcentage de la stat (HEALTH, ATTACK,
   * DEFENSE, SPEED), points de pourcentage de critique (CRIT), or de départ (GOLD) ou
   * pourcentage d'or et de chance d'objet gagnés en combat et dans les coffres (FORTUNE).
   */
  perLevel: number;
  maxLevel: number;
  baseCost: number;
  /** Hausse du prix à chaque niveau, en pourcentage : 100 double le prix. */
  costGrowthPercent: number;
};

export const TOWER_UPGRADES_MAX = 10;
export const TOWER_UPGRADE_PER_LEVEL_RANGES: Record<TowerUpgradeEffect, { min: number; max: number }> = {
  POTION: { min: 1, max: 5 },
  HEALTH: { min: 1, max: 100 },
  ATTACK: { min: 1, max: 100 },
  DEFENSE: { min: 1, max: 100 },
  SPEED: { min: 1, max: 100 },
  CRIT: { min: 1, max: 20 },
  GOLD: { min: 1, max: 10_000 },
  FORTUNE: { min: 1, max: 10 },
};
export const TOWER_UPGRADE_RANGES = {
  maxLevel: { min: 1, max: 20 },
  baseCost: { min: 1, max: 1_000_000 },
  costGrowthPercent: { min: 0, max: 300 },
} as const;
const UPGRADE_ID = /^[a-z0-9_-]{1,24}$/;

export function defaultTowerUpgrades(): TowerUpgradeDef[] {
  return [
    { id: 'potion', enabled: true, name: '', emoji: '', description: '', effect: 'POTION', perLevel: 1, maxLevel: 3, baseCost: 25, costGrowthPercent: 100 },
    { id: 'vigor', enabled: true, name: '', emoji: '', description: '', effect: 'HEALTH', perLevel: 5, maxLevel: 5, baseCost: 40, costGrowthPercent: 100 },
  ];
}

export function normalizeTowerUpgrades(input: unknown): TowerNormalizeResult<TowerUpgradeDef[]> {
  if (!Array.isArray(input)) return { ok: false, error: 'La liste des améliorations est invalide.' };
  if (input.length > TOWER_UPGRADES_MAX) return { ok: false, error: `La Tour compte au plus ${TOWER_UPGRADES_MAX} améliorations.` };
  const seen = new Set<string>();
  const upgrades: TowerUpgradeDef[] = [];
  for (const entry of input) {
    if (!entry || typeof entry !== 'object') return { ok: false, error: 'Amélioration invalide.' };
    const raw = entry as Record<string, unknown>;
    const id = text(raw.id).toLowerCase();
    if (!UPGRADE_ID.test(id)) return { ok: false, error: 'Identifiant d\'amélioration invalide.' };
    if (seen.has(id)) return { ok: false, error: 'Deux améliorations portent le même identifiant.' };
    seen.add(id);
    const effect = TOWER_UPGRADE_EFFECTS.includes(raw.effect as TowerUpgradeEffect) ? (raw.effect as TowerUpgradeEffect) : null;
    if (!effect) return { ok: false, error: 'Effet d\'amélioration inconnu.' };
    const name = text(raw.name);
    if (name.length > TOWER_NAME_MAX) return { ok: false, error: `Le nom ne peut pas dépasser ${TOWER_NAME_MAX} caractères.` };
    const description = text(raw.description);
    if (description.length > TOWER_DESCRIPTION_MAX) {
      return { ok: false, error: `La description ne peut pas dépasser ${TOWER_DESCRIPTION_MAX} caractères.` };
    }
    const perLevelRange = TOWER_UPGRADE_PER_LEVEL_RANGES[effect];
    upgrades.push({
      id,
      enabled: raw.enabled !== false,
      name,
      emoji: text(raw.emoji),
      description,
      effect,
      perLevel: clampInt(raw.perLevel, perLevelRange, perLevelRange.min),
      maxLevel: clampInt(raw.maxLevel, TOWER_UPGRADE_RANGES.maxLevel, 1),
      baseCost: clampInt(raw.baseCost, TOWER_UPGRADE_RANGES.baseCost, 50),
      costGrowthPercent: clampInt(raw.costGrowthPercent, TOWER_UPGRADE_RANGES.costGrowthPercent, 100),
    });
  }
  return { ok: true, value: upgrades };
}

/** Niveaux achetés, bornés au niveau maximal actuel ; une amélioration supprimée n'a plus de niveau. */
export function parseTowerUpgrades(value: unknown, upgrades: readonly TowerUpgradeDef[]): Record<string, number> {
  const record = value && typeof value === 'object' ? (value as Record<string, unknown>) : {};
  const levels: Record<string, number> = {};
  for (const upgrade of upgrades) {
    const raw = Number(record[upgrade.id]);
    levels[upgrade.id] = Number.isFinite(raw) ? Math.min(upgrade.maxLevel, Math.max(0, Math.trunc(raw))) : 0;
  }
  return levels;
}
