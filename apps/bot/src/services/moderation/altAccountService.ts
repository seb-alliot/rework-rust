import {
  LinkedAccountStatus,
  type Sanction,
  type SanctionReport,
} from '@prisma/client';
import prisma from '../../utils/db.js';

/**
 * Service pour la gestion des comptes liés (Main/Alt)
 */

/**
 * Récupère tous les IDs de comptes liés à un utilisateur (inclut l'utilisateur lui-même)
 */
export async function getAllLinkedUserIds(guildId: string, userId: string): Promise<string[]> {
  // Seuls les deux identifiants du lien sont lus : inutile de rapatrier la
  // ligne complete (motif de liaison, horodatages, moderateur...).
  const linkColumns = { user1Id: true, user2Id: true } as const;

  const linked = await prisma.linkedAccount.findMany({
    where: {
      guildId,
      status: LinkedAccountStatus.VALIDATED,
      OR: [
        { user1Id: userId },
        { user2Id: userId }
      ]
    },
    select: linkColumns,
  });

  const ids = new Set<string>();
  ids.add(userId);

  let frontier: string[] = [];
  for (const link of linked) {
    for (const id of [link.user1Id, link.user2Id]) {
      if (!ids.has(id)) {
        ids.add(id);
        frontier.push(id);
      }
    }
  }

  // Parcours de la chaine de liens (rare, mais possible). Chaque tour
  // n'interroge que les identifiants decouverts au tour precedent : la version
  // initiale renvoyait l'ensemble accumule, si bien que les memes liens
  // etaient relus a chaque iteration, avec une clause `IN` qui grossissait
  // pendant que le nombre de resultats nouveaux tendait vers zero.
  while (frontier.length > 0) {
    const moreLinked = await prisma.linkedAccount.findMany({
      where: {
        guildId,
        status: LinkedAccountStatus.VALIDATED,
        OR: [
          { user1Id: { in: frontier } },
          { user2Id: { in: frontier } }
        ]
      },
      select: linkColumns,
    });

    const nextFrontier: string[] = [];
    for (const link of moreLinked) {
      for (const id of [link.user1Id, link.user2Id]) {
        if (!ids.has(id)) {
          ids.add(id);
          nextFrontier.push(id);
        }
      }
    }
    frontier = nextFrontier;
  }

  return Array.from(ids);
}

/**
 * Lie deux comptes officiellement
 */
/**
 * Replie les comptes liés d'un serveur sur un identifiant unique.
 *
 * Un membre qui parie depuis son compte principal et depuis son double compte
 * apparaîtrait deux fois dans un classement, avec ses victoires et sa meilleure
 * série coupées en deux. L'identifiant retenu est le plus petit, comme partout
 * ailleurs dans le bot.
 *
 * Une seule requête, quel que soit le nombre de personnes à replier : le faire
 * compte par compte demanderait autant d'allers-retours que de participants.
 */
export async function buildLinkedAccountFolder(guildId: string): Promise<(id: string) => string> {
  const links = await prisma.linkedAccount.findMany({
    where: { guildId, status: LinkedAccountStatus.VALIDATED },
    select: { user1Id: true, user2Id: true },
  });

  const parents = new Map<string, string>();
  const rootOf = (id: string): string => {
    const parent = parents.get(id);
    if (!parent || parent === id) return id;
    const root = rootOf(parent);
    parents.set(id, root);
    return root;
  };

  for (const link of links) {
    const a = rootOf(link.user1Id);
    const b = rootOf(link.user2Id);
    if (a === b) continue;
    parents.set(a < b ? b : a, a < b ? a : b);
  }

  return rootOf;
}

/**
 * Trouve les sanctions équivalentes sur les comptes alternatifs
 */
export async function findLinkedSanctionsForAltAccounts(sanction: Sanction): Promise<Sanction[]> {
  // Sanction de groupe : les copies sont désignées, pas devinées.
  if (sanction.groupId) {
    return prisma.sanction.findMany({
      where: { guildId: sanction.guildId, groupId: sanction.groupId, id: { not: sanction.id } },
    });
  }

  const linkedIds = await getAllLinkedUserIds(sanction.guildId, sanction.targetUserId);
  const altIds = linkedIds.filter(id => id !== sanction.targetUserId);
  if (altIds.length === 0) return [];

  const oneMinuteMs = 60 * 1000;
  const minCreated = new Date(sanction.createdAt.getTime() - oneMinuteMs);
  const maxCreated = new Date(sanction.createdAt.getTime() + oneMinuteMs);

  const potentialSanctions = await prisma.sanction.findMany({
    where: {
      guildId: sanction.guildId,
      targetUserId: { in: altIds },
      type: sanction.type,
      moderatorUserId: sanction.moderatorUserId,
      createdAt: {
        gte: minCreated,
        lte: maxCreated
      }
    }
  });

  const cleanReason = (r: string) => r.replace('[Synchronisation DC] ', '').replace('[Comptes liés] ', '').trim();
  const cleanS1 = cleanReason(sanction.reason);

  return potentialSanctions.filter(s => {
    const cleanS = cleanReason(s.reason);
    return cleanS === cleanS1 || cleanS.includes(cleanS1) || cleanS1.includes(cleanS);
  });
}

/**
 * Synchronise les rapports de sanction sur les comptes liés (création/mise à jour)
 */
export async function syncAltAccountSanctionReports(
  guildId: string,
  sanctionId: string,
  evidenceLinks: string[],
  sourceReportData?: SanctionReport | null
) {
  const sanction = await prisma.sanction.findUnique({
    where: { id: sanctionId }
  });
  if (!sanction) return;

  const linkedSanctions = await findLinkedSanctionsForAltAccounts(sanction);
  if (linkedSanctions.length === 0) return;

  const sourceReport = sourceReportData || await prisma.sanctionReport.findFirst({
    where: { sanctionId }
  });
  if (!sourceReport) return;

  const { formatSanctionDurationLabel } = await import('./sanctionService.js');

  for (const altSanction of linkedSanctions) {
    const existingReport = await prisma.sanctionReport.findFirst({
      where: { guildId, sanctionId: altSanction.id }
    });

    if (existingReport) {
      await prisma.sanctionReport.update({
        where: { id: existingReport.id },
        data: {
          evidenceLinks,
          brokenRules: sourceReport.brokenRules,
          detailedReason: sourceReport.detailedReason,
          additionalNotes: sourceReport.additionalNotes,
        }
      });
    } else {
      const staffPseudo = altSanction.moderatorTag?.trim() || sourceReport.staffPseudo;
      const memberPseudo = altSanction.targetTag?.trim() || `Utilisateur ${altSanction.targetUserId}`;
      const memberReference = altSanction.targetUserId;
      const sanctionDurationLabel = formatSanctionDurationLabel(altSanction.durationSeconds);

      await prisma.sanctionReport.create({
        data: {
          guildId,
          sanctionId: altSanction.id,
          staffPseudo,
          incidentAt: sourceReport.incidentAt,
          memberPseudo,
          memberReference,
          sanctionType: altSanction.type,
          sanctionDurationLabel,
          brokenRules: sourceReport.brokenRules,
          detailedReason: sourceReport.detailedReason,
          evidenceLinks,
          additionalNotes: sourceReport.additionalNotes,
          createdByUserId: sourceReport.createdByUserId,
          createdByTag: sourceReport.createdByTag,
        }
      });
    }
  }
}
