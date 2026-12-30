import { LinkedAccountStatus, LinkedAccountType } from '@prisma/client';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';
import { getSharingSiblingGuildIds } from './crossServerSanctionService.js';
import type { DcSignal } from './dc/types.js';
import type { BotLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

/**
 * Liens de double comptes déjà posés sur d'AUTRES serveurs.
 *
 * Si le staff d'un autre serveur a déjà lié ce membre à un autre compte, c'est
 * une preuve forte. Plus le nombre de serveurs ayant posé le même lien est
 * élevé, plus le score monte (voir `crossServerLinkScore`).
 *
 * Confidentialité : exactement les mêmes règles que le casier cross-serveur
 * (`getSharingSiblingGuildIds`) - même instance white-label, partage réciproque.
 * On n'expose jamais qui a posé le lien sur le serveur distant, seulement le nom
 * du serveur, le type de lien, son statut et sa date.
 */

const MAX_LINK_ROWS = 400;
const MAX_SUGGESTIONS = 12;
const MAX_REASON_LENGTH = 200;

/** Plafond du bonus de score apporté par les liens distants. */
const CROSS_SERVER_LINK_SCORE_CAP = 85;
/** Poids du serveur le plus probant, puis des suivants (rendements décroissants). */
const FIRST_GUILD_WEIGHT = 40;
const EXTRA_GUILD_WEIGHT = 18;

export type CrossServerLinkGuild = {
  guildId: string;
  guildName: string;
  type: LinkedAccountType;
  status: LinkedAccountStatus;
  reason: string | null;
  linkedAt: string;
};

/**
 * Poids d'un serveur dans le score, selon la nature du lien qu'il porte.
 *
 * Un lien posé à la main par un staff est une décision humaine. Un lien
 * AUTOMATIC n'est que la détection du bot rejouée ailleurs : le compter aussi
 * fort créerait une boucle d'auto-confirmation entre serveurs (A détecte, B lit
 * A et détecte, C lit A et B...). Il pèse donc nettement moins.
 * Un lien REJECTED est une preuve *contre* : il ne compte pas du tout.
 */
function guildWeight(link: { type: LinkedAccountType; status: LinkedAccountStatus }): number {
  if (link.status === LinkedAccountStatus.REJECTED) return 0;
  const manual = link.type === LinkedAccountType.MANUAL;
  if (link.status === LinkedAccountStatus.VALIDATED) return manual ? 1 : 0.6;
  return manual ? 0.5 : 0.3; // PENDING
}

/**
 * Score apporté par un même lien présent sur plusieurs serveurs.
 *
 * Le serveur le plus probant porte l'essentiel du score ; chaque serveur
 * supplémentaire ajoute moins, mais le total reste strictement croissant avec le
 * nombre de serveurs - c'est tout l'intérêt du signal.
 */
export function crossServerLinkScore(links: { type: LinkedAccountType; status: LinkedAccountStatus }[]): number {
  const weights = links.map(guildWeight).filter((w) => w > 0).sort((a, b) => b - a);
  if (weights.length === 0) return 0;
  const raw = FIRST_GUILD_WEIGHT * weights[0]
    + EXTRA_GUILD_WEIGHT * weights.slice(1).reduce((sum, w) => sum + w, 0);
  return Math.min(CROSS_SERVER_LINK_SCORE_CAP, Math.round(raw));
}

function truncateReason(reason: string | null): string | null {
  if (!reason) return null;
  return reason.length > MAX_REASON_LENGTH ? `${reason.slice(0, MAX_REASON_LENGTH)}…` : reason;
}

/**
 * Regroupe par partenaire les liens portant sur `userId` sur les serveurs frères.
 *
 * Cœur commun de la détection et de la fiche membre : une seule requête, pas de
 * client Discord requis (les noms de serveurs sont résolus plus haut).
 */
async function fetchPartnerLinks(
  guildId: string,
  userId: string,
): Promise<Map<string, CrossServerLinkGuild[]> | null> {
  const siblingIds = await getSharingSiblingGuildIds(guildId);
  if (siblingIds === null) return null;
  if (siblingIds.length === 0) return new Map();

  const rows = await prisma.linkedAccount.findMany({
    where: {
      guildId: { in: siblingIds },
      status: { not: LinkedAccountStatus.REJECTED },
      OR: [{ user1Id: userId }, { user2Id: userId }],
    },
    select: {
      guildId: true,
      user1Id: true,
      user2Id: true,
      type: true,
      status: true,
      reason: true,
      createdAt: true,
    },
    orderBy: { createdAt: 'desc' },
    take: MAX_LINK_ROWS,
  });

  const byPartner = new Map<string, CrossServerLinkGuild[]>();
  for (const row of rows) {
    const partnerId = row.user1Id === userId ? row.user2Id : row.user1Id;
    if (partnerId === userId) continue;
    const entries = byPartner.get(partnerId) ?? [];
    entries.push({
      guildId: row.guildId,
      guildName: row.guildId, // résolu plus tard, quand un client Discord est disponible
      type: row.type,
      status: row.status,
      reason: truncateReason(row.reason),
      linkedAt: row.createdAt.toISOString(),
    });
    byPartner.set(partnerId, entries);
  }

  return byPartner;
}

/**
 * Signaux de détection tirés des liens déjà posés sur d'autres serveurs.
 *
 * Un signal par partenaire, dont le score croît avec le nombre de serveurs
 * concernés. Utilisé à l'arrivée d'un membre comme au recalcul depuis le
 * dashboard - aucune dépendance à un objet Discord.
 */
export async function computeCrossServerLinkSignals(guildId: string, userId: string, locale: BotLocale = 'fr'): Promise<DcSignal[]> {
  const o = { locale };
  let byPartner: Map<string, CrossServerLinkGuild[]> | null;
  try {
    byPartner = await fetchPartnerLinks(guildId, userId);
  } catch (err) {
    logger.error('CrossServerLinks', `Erreur calcul des signaux pour ${userId} sur ${guildId}: ${String(err)}`);
    return [];
  }
  if (!byPartner || byPartner.size === 0) return [];

  const signals: DcSignal[] = [];
  for (const [partnerId, guilds] of byPartner) {
    const score = crossServerLinkScore(guilds);
    if (score <= 0) continue;

    const serverCount = new Set(guilds.map((g) => g.guildId)).size;
    const manualCount = guilds.filter((g) => g.type === LinkedAccountType.MANUAL).length;
    const validatedCount = guilds.filter((g) => g.status === LinkedAccountStatus.VALIDATED).length;

    signals.push({
      type: 'cross_server_link',
      score,
      label: (serverCount > 1 ? m.y5_crossServerLinkService_label_many : m.y5_crossServerLinkService_label_one)({ user: partnerId, count: serverCount }, o),
      matchedUserId: partnerId,
      detail: m.y5_crossServerLinkService_detail({
        servers: (serverCount > 1 ? m.y5_crossServerLinkService_server_many : m.y5_crossServerLinkService_server_one)({ count: serverCount }, o),
        validated: (validatedCount > 1 ? m.y5_crossServerLinkService_validated_many : m.y5_crossServerLinkService_validated_one)({ count: validatedCount }, o),
        manual: (manualCount > 1 ? m.y5_crossServerLinkService_manual_many : m.y5_crossServerLinkService_manual_one)({ count: manualCount }, o),
      }, o),
    });
  }

  // Les partenaires les plus corroborés d'abord : c'est ce que le staff doit voir.
  signals.sort((a, b) => b.score - a.score);
  return signals.slice(0, MAX_SUGGESTIONS);
}
