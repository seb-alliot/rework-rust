/**
 * Périodes d'XP boostée : multiplicateur en cours pour le calcul des gains,
 * création et arrêt depuis le dashboard, annonces de début et de fin.
 */
import { xpBoostStatus, type XpBoostInput } from '@kotbo/shared';
import prisma from '../../utils/db.js';

/** Boosts du serveur à venir, en cours et terminés depuis moins de 30 jours (sans les boosts personnels). */
export async function listXpBoosts(guildId: string, now = new Date()) {
  return prisma.xpBoost.findMany({
    where: { guildId, userId: null, endsAt: { gt: new Date(now.getTime() - 30 * 86_400_000) } },
    orderBy: { startsAt: 'desc' },
    take: 50,
  });
}

export async function createXpBoost(guildId: string, input: XpBoostInput & { userId?: string | null }, createdById: string) {
  return prisma.xpBoost.create({ data: { guildId, ...input, createdById } });
}

/**
 * Un boost en cours s'arrête (sa fin passe à maintenant, le balayage annonce
 * la fin) ; un boost à venir ou terminé est supprimé. `false` : introuvable.
 */
export async function stopOrDeleteXpBoost(guildId: string, boostId: string, now = new Date()): Promise<boolean> {
  const boost = await prisma.xpBoost.findFirst({ where: { id: boostId, guildId, userId: null } });
  if (!boost) return false;
  if (xpBoostStatus(boost, now) === 'active') {
    await prisma.xpBoost.update({ where: { id: boostId }, data: { endsAt: now } });
  } else {
    await prisma.xpBoost.delete({ where: { id: boostId } });
  }
  return true;
}
