/**
 * Exemplaires d'objets : les exemplaires forgés ou enchantés, distincts de la pile.
 *
 * `RpgInventoryItem.quantity` compte tous les exemplaires d'un objet. Chaque instance en
 * désigne un seul, porteur de sa progression (forge, enchantements) ; les exemplaires
 * ordinaires sont la différence. Forger son épée ne rend donc plus +2 les épées ramassées
 * ensuite, et un exemplaire +1 ne s'empile ni avec un +2 ni avec un ordinaire.
 *
 * Invariants :
 * - au plus autant d'instances que d'exemplaires ;
 * - au plus une instance `equipped` par (profil, objet), un objet n'occupant qu'un
 *   emplacement. Sans instance marquée, l'objet porté est un exemplaire ordinaire ;
 * - une instance revenue à +0 sans enchantement est supprimée : l'exemplaire redevient
 *   ordinaire et rejoint la pile.
 *
 * Ce module est volontairement sans dépendance métier : la forge, l'autel d'enchantement
 * et le service d'économie s'en servent tous, un module partagé évite les cycles d'imports.
 */

import type { Prisma } from '@prisma/client';
import { type EnchantStack } from './rpgEnchantments.js';

/** Un exemplaire sans forge ni enchantement n'a pas à exister : c'est un exemplaire ordinaire. */
export function isBlankProgression(progression: { upgrade: number; enchants: EnchantStack[] }): boolean {
  return progression.upgrade <= 0 && progression.enchants.length === 0;
}

/**
 * Exemplaires d'un objet, dans une transaction qui a verrouillé le profil : total, forgés,
 * ordinaires, et si l'exemplaire porté est un exemplaire forgé.
 */
export async function countCopies(tx: Prisma.TransactionClient, rpgProfileId: string, itemId: string) {
  const [stock, instances] = await Promise.all([
    tx.rpgInventoryItem.findUnique({
      where: { rpgProfileId_itemId: { rpgProfileId, itemId } },
      select: { quantity: true },
    }),
    tx.rpgItemInstance.findMany({ where: { rpgProfileId, itemId }, select: { equipped: true } }),
  ]);
  const quantity = Math.max(0, stock?.quantity ?? 0);
  const plain = Math.max(0, quantity - instances.length);
  return { quantity, instances: instances.length, plain, wornInstance: instances.some((instance) => instance.equipped) };
}
