import {
  Client,
} from 'discord.js';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';
import {
  broadcastDashboardStateChange,
} from '../../api/shared.js';
import type { ClanMemberContribution } from '@prisma/client';
import { MAX_CLAN_SEASON_POINTS } from '@kotbo/shared';
import { queueClanPointsFeed } from './clanPointsFeedService.js';

/** Origines possibles d'un gain de points de clan, telles qu'affichées côté public. */
export type ClanContributionSource =
  | 'XP' | 'ADMIN' | 'BOOST' | 'DAILY_ALGO' | 'BET' | 'DEBT' | 'DROP' | 'QUESTION'
  // Les primes du podium des parieurs gardent leur marche : versées sur la saison
  // suivante, elles y apparaîtraient sinon comme un pari gagné le premier jour.
  | 'BET_TOP1' | 'BET_TOP2' | 'BET_TOP3'
  // Les trois origines du RPG sont distinguées : le flux public dit d'où vient le gain,
  // un boss valant rarement le même effort qu'un monstre croisé au hasard.
  | 'RPG_BOSS' | 'RPG_MOB' | 'RPG_ITEM'
  // Le raid hebdomadaire se distingue du boss solo : c'est un gain collectif, versé une
  // fois par semaine, que le flux public ne doit pas confondre avec du farm individuel.
  | 'RPG_RAID'
  // Une quête d'équipe se gagne à plusieurs sur une fenêtre donnée : le flux public doit
  // pouvoir la distinguer d'un raid comme d'un gain individuel.
  | 'RPG_QUEST'
  // La prime du premier vainqueur d'une créature : un exploit unique, que le flux public
  // met en avant plutôt que de le noyer parmi les boss et les monstres ordinaires.
  | 'RPG_FIRST_KILL'
  // Une série du carnet de pêche terminée : un palier atteint une fois par joueur.
  | 'RPG_FISHBOOK'
  // Un palier ou un article de la Tour, le mode roguelite du RPG.
  | 'RPG_TOWER'
  // Un étage conquis ou le podium de la Tour de clan hebdomadaire.
  | 'RPG_TOWER_CLAN';

/**
 * Crédite des points de clan pour une saison et renvoie le montant réellement
 * inscrit.
 *
 * Le total d'une saison vit dans une colonne `Int`. Sans plafond, un barème mal
 * calibré finit par déborder l'entier 32 bits : Postgres rejette alors
 * l'écriture au milieu de l'attribution, et le `catch` qui entoure les appelants
 * fait disparaître le gain sans trace exploitable. On incrémente puis on ramène
 * au plafond, ce qui reste juste quand deux gains arrivent en même temps.
 *
 * Un montant négatif est accepté (retrait manuel décidé par un administrateur).
 * Le score d'un membre est alors ramené à zéro plutôt que de passer sous la
 * barre : personne ne doit se retrouver avec un score négatif au classement.
 *
 * `allowNegativeBalance` lève ce plancher, et sert au pseudo-membre qui porte
 * les points donnés au clan entier : le total d'un clan étant la somme de
 * toutes ses lignes, c'est la seule façon de retirer des points à un clan dont
 * le score vient des membres. Le solde reste borné à l'opposé du plafond, pour
 * la même raison qu'en haut : sous -2 147 483 648, Postgres rejette l'écriture.
 *
 * Un membre endetté voit son gain servir d'abord à rembourser : c'est le seul
 * point de passage commun à toutes les origines de points, donc le seul endroit
 * où le remboursement ne peut pas être oublié par un module. `skipDebt` le
 * court-circuite pour un mouvement qui rend ce qui vient d'être pris au lieu
 * d'apporter un gain - le remboursement d'une mise annulée - qui irait sinon
 * solder une dette que l'annulation vient déjà d'effacer.
 */
export async function creditClanContribution(params: {
  guildId: string;
  clanId: string;
  userId: string;
  season: number;
  amount: number;
  allowNegativeBalance?: boolean;
  skipDebt?: boolean;
}): Promise<{ granted: number; contribution: ClanMemberContribution | null; debtRepaid: number }> {
  const { guildId, clanId, userId, season, allowNegativeBalance = false, skipDebt = false } = params;
  let amount = params.amount;
  if (!Number.isFinite(amount) || amount === 0) return { granted: 0, contribution: null, debtRepaid: 0 };

  // Le remboursement précède l'écriture : le classement ne doit jamais afficher,
  // même une fraction de seconde, des points déjà engagés ailleurs.
  let debtRepaid = 0;
  if (amount > 0 && !skipDebt) {
    const { settleDebtFromGain } = await import('./clanDebtService.js');
    const settled = await settleDebtFromGain(guildId, userId, amount);
    debtRepaid = settled.repaid;
    amount = settled.credited;

    // Le remboursement est journalisé à part, en négatif. Sans cette ligne, le
    // flux public n'afficherait que le solde net d'un gain : un membre qui
    // gagne 100 en devant 70 y verrait « +30 », sans rien qui explique l'écart
    // avec le montant annoncé sur Discord.
    if (debtRepaid > 0) {
      await logClanContribution(guildId, clanId, userId, -debtRepaid, 'DEBT', season);
    }
    if (amount === 0) return { granted: 0, contribution: null, debtRepaid };
  }

  const where = { guildId_clanId_userId_season: { guildId, clanId, userId, season } };

  // Un retrait sur une ligne inexistante n'a rien à retirer : la créer laisserait
  // un participant à zéro point dans les classements.
  if (amount < 0 && !allowNegativeBalance) {
    const existing = await prisma.clanMemberContribution.findUnique({ where, select: { xp: true } });
    if (!existing) return { granted: 0, contribution: null, debtRepaid };
  }

  const contribution = await prisma.clanMemberContribution.upsert({
    where,
    update: { xp: { increment: amount } },
    create: { guildId, clanId, userId, season, xp: amount },
  });

  const minimum = allowNegativeBalance ? -MAX_CLAN_SEASON_POINTS : 0;
  const bounded = Math.min(MAX_CLAN_SEASON_POINTS, Math.max(minimum, contribution.xp));
  if (bounded === contribution.xp) return { granted: amount, contribution, debtRepaid };

  const clamped = await prisma.clanMemberContribution
    .update({ where, data: { xp: bounded } })
    .catch(() => null);
  logger.warn(
    'ClanService',
    contribution.xp < 0
      ? `Retrait borné pour ${userId} dans le clan ${clanId} : total ramené à ${bounded}.`
      : `Plafond de points de saison atteint pour ${userId} dans le clan ${clanId}, gain rogné.`,
  );

  return {
    granted: amount - (contribution.xp - bounded),
    contribution: clamped ?? contribution,
    debtRepaid,
  };
}

/**
 * Journalise un gain de points de clan pour le flux « derniers scores » public.
 * `source` : 'XP' (progression), 'ADMIN' (attribution manuelle), 'BOOST' (boost du
 * serveur), 'DAILY_ALGO' (conversion des points de la semaine), 'BET' (pari
 * entre deux membres), 'BET_TOP1' à 'BET_TOP3' (prime du podium des parieurs de
 * la saison écoulée), 'DEBT' (part d'un gain partie en remboursement),
 * 'DROP' (drop aléatoire ramassé dans un salon), 'RPG_BOSS' ou 'RPG_MOB' (créature
 * vaincue) et 'RPG_ITEM' (objet de la boutique RPG consommé).
 * `userId` : identifiant du membre, ou 'system_manual_points' pour un gain
 * attribué au clan entier (affiché au nom du clan côté public).
 * `credit` : part du mouvement financée à crédit, quand il y en a une. Elle ne
 * s'ajoute pas au montant - elle n'a bougé aucun score - mais elle explique le
 * remboursement qui apparaîtra plus tard dans le flux. Une mise entièrement à
 * crédit se journalise donc avec un montant nul et cette seule part.
 * Best-effort : n'interrompt jamais le flux appelant en cas d'erreur.
 */
export async function logClanContribution(
  guildId: string,
  clanId: string,
  userId: string,
  amount: number,
  source: ClanContributionSource,
  season: number,
  credit?: number,
  /** Faux : le gain n'est pas relayé sur Discord, l'appelant y publie son propre bilan. */
  relay = true,
): Promise<void> {
  try {
    const creditShare = credit && credit > 0 ? Math.floor(credit) : null;
    if (!amount && !creditShare) return;
    await prisma.clanContributionEvent.create({
      data: { guildId, clanId, userId, amount, source, season, credit: creditShare },
    });
    if (relay) queueClanPointsFeed(guildId, { clanId, userId, amount, source, credit: creditShare });
  } catch (err) {
    logger.error('ClanService', `Erreur lors de la journalisation d'un gain de clan (${clanId}, ${userId}):`, err);
  }
}

/**
 * Attribue des points de clan à plusieurs membres d'un coup.
 *
 * Fonction **générique et sans opinion** : elle reçoit des montants déjà calculés
 * et un simple libellé d'origine. C'est volontaire - les clans n'ont pas à
 * connaître aucun autre module. Le sens de la dépendance va
 * toujours du module appelant vers les clans, jamais l'inverse.
 *
 * Ne fait rien si les clans sont désactivés, si aucun clan n'existe, ou pour un
 * membre qui n'appartient à aucun clan : ces cas sont normaux, pas des erreurs.
 *
 * Retourne, par identifiant d'origine, le nombre de points réellement attribués.
 */
export async function awardClanPointsToMembers(params: {
  guildId: string;
  client: Client;
  source: ClanContributionSource;
  /** Montants déjà calculés et arrondis par l'appelant. */
  awards: Array<{ userId: string; amount: number }>;
  reason?: string;
}): Promise<Map<string, number>> {
  const granted = new Map<string, number>();

  const positiveAwards = params.awards.filter((award) => award.amount > 0);
  if (positiveAwards.length === 0) return granted;

  const guildConfig = await prisma.guild.findUnique({
    where: { id: params.guildId },
    select: { clansEnabled: true, currentClanSeason: true },
  });

  if (!guildConfig?.clansEnabled) return granted;

  const clans = await prisma.clan.findMany({
    where: { guildId: params.guildId },
    select: { id: true, name: true, roleId: true },
  });
  if (clans.length === 0) return granted;

  const discordGuild = params.client.guilds.cache.get(params.guildId)
    ?? await params.client.guilds.fetch(params.guildId).catch(() => null);
  if (!discordGuild) return granted;

  const { getAllLinkedUserIds } = await import('../moderation/altAccountService.js');

  for (const award of positiveAwards) {
    try {
      const member = discordGuild.members.cache.get(award.userId)
        ?? await discordGuild.members.fetch(award.userId).catch(() => null);

      // Membre parti du serveur : on n'attribue rien, sans lever d'erreur.
      if (!member || member.user.bot) continue;

      const memberClanRole = member.roles.cache.find((role) => clans.some((clan) => clan.roleId === role.id));
      if (!memberClanRole) continue; // Aucun clan : cas normal.

      const clan = clans.find((entry) => entry.roleId === memberClanRole.id);
      if (!clan) continue;

      // Identifiant canonique : sans ça, un membre avec un double compte se
      // retrouverait avec deux lignes de contribution pour la même saison.
      const linkedIds = await getAllLinkedUserIds(params.guildId, member.id).catch(() => [member.id]);
      const canonicalUserId = linkedIds.sort()[0] ?? member.id;

      await creditClanContribution({
        guildId: params.guildId,
        clanId: clan.id,
        userId: canonicalUserId,
        season: guildConfig.currentClanSeason,
        amount: award.amount,
      });

      await logClanContribution(
        params.guildId,
        clan.id,
        canonicalUserId,
        award.amount,
        params.source,
        guildConfig.currentClanSeason,
        undefined,
      );

      granted.set(award.userId, award.amount);
    } catch (err) {
      logger.error('ClanService', `Erreur lors de l'attribution de points de clan à ${award.userId} :`, err);
    }
  }

  if (granted.size > 0) {
    const total = [...granted.values()].reduce((sum, value) => sum + value, 0);
    logger.info(
      'ClanService',
      `${total} point(s) de clan attribué(s) à ${granted.size} membre(s) (${params.source}${params.reason ? ` · ${params.reason}` : ''}) sur ${params.guildId}.`,
    );
    broadcastDashboardStateChange(params.guildId, 'clans_updated');

    // Les pages publiques servent une reponse mise en cache trente secondes : sans cette
    // invalidation, des points gagnes a l'instant mettaient jusqu'a une demi-minute a
    // apparaitre, ce qui se lit comme un compteur qui ne bouge pas. Seules les deux cles
    // concernees sont retirees : balayer tout le prefixe du serveur reviendrait a vider
    // l'analytique a chaque monstre vaincu.
    const { cache } = await import('../../utils/cache.js');
    await Promise.all([
      cache.delete(`guild:${params.guildId}:public-clans`),
      cache.delete(`guild:${params.guildId}:public-rpg`),
    ]).catch(() => null);
  }

  return granted;
}
