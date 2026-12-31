/**
 * Délais entre deux combats, réglés par serveur.
 *
 * Les monstres ordinaires et les boss ont chacun leur verrou (`lastBattle` et
 * `lastBossBattle`) : un serveur qui laisse enchaîner les boss ne doit pas pour autant
 * supprimer l'attente entre deux monstres, et inversement.
 */

export const FIGHT_COOLDOWN_SEC_RANGE = { min: 0, max: 3600 } as const;
export const BOSS_COOLDOWN_MIN_RANGE = { min: 0, max: 1440 } as const;

/**
 * Traque : combat contre une créature choisie, plus cher qu'une rencontre au hasard.
 *
 * Les surcoûts sont des pourcentages entiers du combat ordinaire, réglés par serveur. À
 * 100 %, traquer ne coûte pas plus que combattre : c'était le cas avant, et choisir sa
 * cible valait alors toujours mieux que de s'en remettre au hasard.
 */
export const HUNT_ENERGY_PERCENT_RANGE = { min: 100, max: 500 } as const;
export const HUNT_COOLDOWN_PERCENT_RANGE = { min: 100, max: 1000 } as const;
