/**
 * Contenu de la Tour qui donne du relief aux combats et à l'exploration : traits des
 * monstres, mécaniques des gardiens, effets uniques des reliques et événements.
 *
 * Catalogues fixes et constantes, sans aucun import : la carte, les règles et le moteur les
 * partagent sans risque de dépendance circulaire. Les libellés sont traduits par le panneau.
 */

// ─────────────────────────────────────────────────────────────
// Traits des monstres
// ─────────────────────────────────────────────────────────────

/**
 * Trait visible avant le combat, qui appelle une réponse : un monstre blindé récompense le
 * perce-armure, un vampire une mise à mort rapide, un épineux la prudence.
 */
export const TOWER_TRAITS = ['ARMORED', 'VAMPIRIC', 'SWIFT', 'THORNY', 'BERSERK', 'REGENERATING'] as const;
export type TowerTrait = (typeof TOWER_TRAITS)[number];

/** Traits imposés à une salle au plus. */
export const TOWER_ROOM_TRAITS_MAX = 2;
// ─────────────────────────────────────────────────────────────
// Mécaniques des gardiens
// ─────────────────────────────────────────────────────────────

/** Mécanique propre à un gardien, en plus de ses coups puissants et de sa rage. */
export const TOWER_BOSS_MECHANICS = ['SHIELD', 'SUMMONER', 'PHASES'] as const;
export type TowerBossMechanic = (typeof TOWER_BOSS_MECHANICS)[number];
/** Réglage d'une salle de gardien : tirée au hasard, aucune, ou imposée. */
export const TOWER_MECHANIC_CHOICES = ['RANDOM', 'NONE', ...TOWER_BOSS_MECHANICS] as const;
export type TowerMechanicChoice = (typeof TOWER_MECHANIC_CHOICES)[number];

// ─────────────────────────────────────────────────────────────
// Reliques
// ─────────────────────────────────────────────────────────────

/** Effet unique d'une relique, au-delà de ses stats. */
export const TOWER_RELIC_PERKS = ['FIRST_STRIKE', 'LAST_STAND', 'EXECUTE', 'GUARDIAN_POTION', 'SHARD_SEEKER'] as const;
export type TowerRelicPerk = (typeof TOWER_RELIC_PERKS)[number];

// ─────────────────────────────────────────────────────────────
// Événements
// ─────────────────────────────────────────────────────────────

/** Choix narratif d'une salle d'événement. Chaque événement propose deux options. */
export const TOWER_EVENTS = ['BLOOD_ALTAR', 'GAMBLER', 'SPRING', 'BLACKSMITH', 'CURSED_PACT'] as const;
export type TowerEventId = (typeof TOWER_EVENTS)[number];
export const TOWER_EVENT_CHOICES = ['RANDOM', ...TOWER_EVENTS] as const;
export type TowerEventChoice = (typeof TOWER_EVENT_CHOICES)[number];

// ─────────────────────────────────────────────────────────────
// Salles d'étage : mimique, mercenaire, piège ; ambiances d'étage
// ─────────────────────────────────────────────────────────────

/**
 * Chaleur : des malédictions que le joueur s'impose au départ, chacune contre plus d'éclats.
 * FEROCIOUS : monstres plus robustes et plus forts. FAMINE : tous les soins réduits de moitié.
 * GREED : marchands plus chers. DRY : départ sans potion.
 */
export const TOWER_HEATS = ['FEROCIOUS', 'FAMINE', 'GREED', 'DRY'] as const;
export type TowerHeat = (typeof TOWER_HEATS)[number];
