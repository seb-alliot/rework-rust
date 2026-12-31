/**
 * Pictogrammes du module RPG.
 *
 * Le hub s'écrivait entièrement en emojis Unicode. Rendu différent sur chaque
 * plateforme, aucune parenté visuelle d'un écran à l'autre, et des glyphes qui
 * ne disaient rien du jeu (🦺 pour une armure, 🧬 pour une fiche de
 * personnage). Le module partage désormais le jeu d'icônes Lucide déjà utilisé
 * par le reste du bot : un seul trait, une seule palette, et chaque écran se
 * lit comme une partie du même client de jeu.
 *
 * Tout passe par `icon()` : `E` renvoie une chaîne vide pour une clé inconnue,
 * et `setEmoji('')` fait rejeter le message entier par Discord. Un repli
 * Unicode explicite vaut mieux qu'un panneau qui ne s'affiche pas.
 */

import { E, UNICODE_FALLBACKS } from '../../../utils/emojis.js';

/** Repli de dernier recours : ni emoji d'application, ni fallback déclaré. */
const LAST_RESORT = '•';

export function icon(key: string): string {
  return E[key] || UNICODE_FALLBACKS[key] || LAST_RESORT;
}

/** Icône de rareté d'un objet. Une teinte par rang, un seul glyphe. */
export function rarityIcon(rarity: string | null | undefined): string {
  switch (rarity) {
    case 'UNCOMMON': return icon('rarUncommon');
    case 'RARE': return icon('rarRare');
    case 'EPIC': return icon('rarEpic');
    case 'LEGENDARY': return icon('rarLegendary');
    case 'COMMON': return icon('rarCommon');
    default: return '';
  }
}

/**
 * Couleurs d'accent du module.
 *
 * Tous les écrans du RPG portaient le blurple générique du bot : le jeu avait
 * exactement la même allure qu'un panneau de modération. Une teinte par
 * territoire donne au module une direction artistique à lui, et permet de
 * reconnaître un écran à sa tranche avant même de l'avoir lu.
 *
 * Les valeurs sont des entiers : `ContainerBuilder.setAccentColor` n'accepte
 * pas les `ColorResolvable` de `COLORS`.
 */
export const RPG_COLORS = {
  /** Fiche, inventaire, personnage : l'améthyste est la signature du module. */
  hub: 0x8b5cf6,
  /** Boutique, marché noir, paiements : tout ce qui se monnaie. */
  trade: 0xd9a441,
  /** Combat, boss, raid : tout ce qui saigne. */
  combat: 0xd64545,
  /** Guilde, clans, guerre : tout ce qui se joue à plusieurs. */
  team: 0x3f8ecc,
  /** Craft, forge, enchantement : l'établi. */
  craft: 0xa1663a,
  /** Voyage, bestiaire : le dehors. */
  wild: 0x3fa66a,
} as const;
