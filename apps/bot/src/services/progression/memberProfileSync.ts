import prisma from '../../utils/db.js';

/**
 * Fiches de membre creees sans attendre un premier message.
 *
 * Une fiche (`MemberProfile`) existe par serveur, mais la description et la
 * visibilite que le membre regle depuis « Mon espace » sont les siennes, pas
 * celles d'un serveur : elles sont recopiees sur chaque fiche. Sans cela, la
 * fiche la plus recemment touchee - donc le serveur ou il a ecrit en dernier -
 * s'affichait sans la description enregistree ailleurs.
 */

/**
 * Reprend la description et la visibilite deja reglees ailleurs sur la fiche
 * d'un serveur qui n'en a pas encore - a l'arrivee sur un nouveau serveur.
 */
export async function inheritSharedProfileFields(userId: string, guildId: string): Promise<void> {
  const [target, source] = await Promise.all([
    prisma.memberProfile.findUnique({
      where: { guildId_userId: { guildId, userId } },
      select: { bio: true },
    }),
    prisma.memberProfile.findFirst({
      where: { userId, guildId: { not: guildId }, bio: { not: null } },
      select: { bio: true, isProfilePrivate: true },
      orderBy: { updatedAt: 'desc' },
    }),
  ]);
  if (!target || target.bio !== null || !source) return;

  await prisma.memberProfile.update({
    where: { guildId_userId: { guildId, userId } },
    data: { bio: source.bio, isProfilePrivate: source.isProfilePrivate },
  });
}
