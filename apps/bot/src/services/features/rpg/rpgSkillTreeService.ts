/**
 * Progression dans l'arbre de compétences.
 *
 * Le catalogue (`rpgSkillTree.ts`) est statique ; seul l'achat vit en base. Ce service
 * est la seule porte d'entrée en écriture : il vérifie le niveau, les prérequis, le rang
 * et le solde de points dans la MÊME transaction que l'achat, pour qu'un double clic ne
 * puisse pas acheter deux fois le même rang avec un seul point.
 */

import prisma from '../../../utils/db.js';
import { type RpgSkill } from './rpgClasses.js';
import { aggregateNodeBonuses, skillsFromNodes, type SkillNodeBonus } from './rpgSkillTree.js';

/** Bonus et compétences accordés par l'arbre d'un profil. Lecture seule, sans état de vue. */
export async function loadSkillTreeEffects(rpgProfileId: string): Promise<{
  bonuses: Required<SkillNodeBonus>;
  skills: RpgSkill[];
}> {
  const unlocks = await prisma.rpgSkillUnlock.findMany({
    where: { rpgProfileId },
    select: { nodeId: true, rank: true },
  });

  return { bonuses: aggregateNodeBonuses(unlocks), skills: skillsFromNodes(unlocks) };
}
