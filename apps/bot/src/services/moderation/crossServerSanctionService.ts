import prisma from '../../utils/db.js';

/**
 * Casier "cross-serveur".
 *
 * Objectif : dans le casier d'un membre (commande /casier + modal dashboard), afficher
 * si le même utilisateur - ou l'un de ses comptes liés (DC) - a déjà été sanctionné sur
 * un AUTRE serveur du bot.
 *
 * Règles de confidentialité :
 *  - Le partage est scopé à la même instance white-label (`Guild.instanceId`). Deux
 *    opérateurs de bot différents ne voient jamais les données l'un de l'autre.
 *  - Réciprocité : un serveur dont `crossServerSanctionsEnabled` est désactivé ne partage
 *    plus ses sanctions ET ne voit plus celles des autres.
 *  - On n'expose pas le modérateur des sanctions étrangères (seulement type, durée,
 *    raison, date, statut et le nom du serveur source).
 *
 * Performance : le résultat est mémoïsé (cache L1 mémoire + L2 Redis) avec un TTL court,
 * la clé dépendant du serveur courant et de l'ensemble trié des comptes liés. On évite
 * ainsi de recalculer à chaque ouverture / clic dans le casier.
 */

const MAX_SIBLING_GUILDS = 200;

/**
 * Serveurs avec lesquels `guildId` partage ses donnees de moderation.
 *
 * Meme instance white-label, partage active des deux cotes, serveur courant exclu.
 * Retourne `null` si le serveur courant ne participe pas au partage : la
 * reciprocite veut qu'il ne voie alors rien non plus. Un tableau vide signifie
 * qu'il participe mais n'a aucun serveur frere.
 *
 * Partage par le casier cross-serveur et par la detection de double comptes, qui
 * doivent obeir exactement aux memes regles de confidentialite.
 */
export async function getSharingSiblingGuildIds(guildId: string): Promise<string[] | null> {
  const self = await prisma.guild.findUnique({
    where: { id: guildId },
    select: { instanceId: true, crossServerSanctionsEnabled: true },
  });

  // Le serveur courant doit exister et participer au partage.
  if (!self || !self.crossServerSanctionsEnabled) return null;

  const siblings = await prisma.guild.findMany({
    where: {
      instanceId: self.instanceId ?? null,
      crossServerSanctionsEnabled: true,
      id: { not: guildId },
    },
    select: { id: true },
    take: MAX_SIBLING_GUILDS,
  });

  return siblings.map((g) => g.id);
}
