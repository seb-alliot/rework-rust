/**
 * Rôles de palier : création automatique, attribution en masse, et remise à
 * niveau des paliers après un changement d'échelle.
 *
 * Associer vingt rôles un par un dans le dashboard était le vrai coût d'entrée
 * du module : les rôles n'existent pas encore, il faut les créer à la main dans
 * Discord, puis les rattacher un par un. Le bot sait faire les deux, et
 * l'attribution rétroactive - que le module ne faisait qu'au prochain gain de
 * RP, donc jamais pour un membre inactif - devient une action explicite.
 */

import type { Prisma } from '@prisma/client';
import { Client, PermissionFlagsBits, type Guild as DiscordGuild, type GuildMember } from 'discord.js';
import { rankedTierIndex, type RankedLadder } from '@kotbo/shared';
import prisma, { prismaRead } from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';
import {
  getGuildLadder,
  getRankedConfigSafe,
  getTierRoles,
  setTierRole,
  updateRankedConfig,
  type TierRoleMapping,
} from './rankedConfigService.js';

const LOG_TAG = 'RankedTierRoles';

/** Rythme de l'attribution en masse, calé sur celui du rangement de niveaux. */
const SYNC_PAUSE_MS = 1_100;

// ---------------------------------------------------------------------------
// Association des rôles
// ---------------------------------------------------------------------------

/**
 * Allume l'attribution des rôles de palier si elle ne l'est pas déjà.
 *
 * Poser ou créer un rôle sans l'allumer laisserait le staff croire que la
 * récompense est en place alors qu'aucun membre ne la recevrait : c'était le
 * cas depuis le dashboard, où l'interrupteur se règle à part.
 */
async function enableTierRoles(guildId: string): Promise<void> {
  const config = await getRankedConfigSafe(guildId);
  if (config?.tierRolesEnabled) return;
  await updateRankedConfig(guildId, { tierRolesEnabled: true });
}

/** Associe un rôle à un palier et allume l'attribution. */
export async function linkTierRole(guildId: string, tierKey: string, roleId: string): Promise<TierRoleMapping> {
  const mapping = await setTierRole(guildId, tierKey, roleId);
  await enableTierRoles(guildId);
  return mapping;
}

// ---------------------------------------------------------------------------
// Écriture des rôles d'un membre
// ---------------------------------------------------------------------------

export type TierRoleWriteOutcome = 'unchanged' | 'updated' | 'failed';

/**
 * Aligne les rôles de palier d'un membre sur le rôle visé.
 *
 * Point de passage commun au gain de RP, au decay et à l'attribution en masse.
 * Un refus de Discord - le plus souvent un rôle placé au-dessus de celui du
 * bot - est rendu comme un échec plutôt qu'avalé : compté comme une mise à
 * jour, il faisait croire au staff que la passe avait fonctionné.
 */
export async function applyMemberTierRoles(
  member: GuildMember,
  targetRoleId: string | null,
  managedRoleIds: string[],
  exclusive: boolean,
): Promise<TierRoleWriteOutcome> {
  const toAdd = targetRoleId && !member.roles.cache.has(targetRoleId) ? [targetRoleId] : [];
  const toRemove = exclusive
    ? managedRoleIds.filter((roleId) => roleId !== targetRoleId && member.roles.cache.has(roleId))
    : [];
  if (toAdd.length === 0 && toRemove.length === 0) return 'unchanged';

  const removed = toRemove.length === 0 || await member.roles.remove(toRemove).then(() => true, (err) => {
    logger.warn(LOG_TAG, `Retrait des rôles de palier impossible pour ${member.id}:`, err);
    return false;
  });
  const added = toAdd.length === 0 || await member.roles.add(toAdd).then(() => true, (err) => {
    logger.warn(LOG_TAG, `Attribution du rôle de palier impossible pour ${member.id}:`, err);
    return false;
  });
  return removed && added ? 'updated' : 'failed';
}

// ---------------------------------------------------------------------------
// Création des rôles
// ---------------------------------------------------------------------------

export type TierRoleProvisionResult = {
  created: number;
  /** Paliers déjà associés à un rôle vivant : rien à faire. */
  kept: number;
  failed: number;
  error?: string;
};

export type TierRoleDeletionResult = {
  /** Rôles réellement supprimés de Discord. */
  deleted: number;
  /** Associations retirées sans suppression : le rôle avait déjà disparu. */
  cleared: number;
  /** Rôles laissés en place : hors de portée du bot, ou refus de l'API. */
  failed: number;
  error?: string;
};

// ---------------------------------------------------------------------------
// Paliers des membres après un changement d'échelle
// ---------------------------------------------------------------------------

/**
 * Réaligne la colonne `tierKey` sur la nouvelle échelle.
 *
 * Le RP ne bouge pas : seul le palier qu'il occupe change. Sans ce passage, un
 * membre inactif garderait une clé de palier absente de l'échelle, et son profil
 * afficherait un palier qui n'existe plus.
 */
export async function resyncRankedTiers(
  guildId: string,
  ladder: RankedLadder,
  db: Prisma.TransactionClient = prisma,
): Promise<number> {
  let changed = 0;

  for (let index = 0; index < ladder.length; index++) {
    const tier = ladder[index];
    const next = ladder[index + 1];
    const result = await db.rankedMember.updateMany({
      where: {
        guildId,
        // Le premier palier ramasse aussi un RP négatif, qu'aucun chemin ne
        // produit aujourd'hui mais qu'un ajustement manuel pourrait poser.
        rp: {
          ...(index === 0 ? {} : { gte: tier.minRp }),
          ...(next ? { lt: next.minRp } : {}),
        },
        tierKey: { not: tier.key },
      },
      data: { tierKey: tier.key },
    });
    changed += result.count;
  }

  return changed;
}

export type TierRoleMove = { from: string; to: string; roleId: string };

/**
 * Reports d'associations à faire quand l'échelle change de clés.
 *
 * Les clés dépendent des divisions (`GOLD_2` avec trois divisions, `GOLD` sans) :
 * changer la courbe laissait les rôles rattachés à des clés disparues, et les
 * nouveaux paliers sans rôle. Une association orpheline passe au premier palier
 * libre de la même famille, divisions dans l'ordre. Quand plusieurs divisions
 * fusionnent en une, seule la plus basse est reportée : les autres restent
 * associées à leur ancienne clé, ce qui permet encore au mode exclusif de les
 * retirer et au dashboard de les supprimer.
 */
export function planTierRoleRemap(
  previous: RankedLadder,
  next: RankedLadder,
  mappings: TierRoleMapping[],
): TierRoleMove[] {
  const nextKeys = new Set(next.map((tier) => tier.key));
  const taken = new Set(mappings.filter((mapping) => nextKeys.has(mapping.tierKey)).map((mapping) => mapping.tierKey));
  const previousByKey = new Map(previous.map((tier) => [tier.key, tier]));

  const orphans = mappings
    .filter((mapping) => !nextKeys.has(mapping.tierKey) && previousByKey.has(mapping.tierKey))
    .map((mapping) => ({ mapping, tier: previousByKey.get(mapping.tierKey)! }))
    .sort((a, b) => a.tier.minRp - b.tier.minRp);

  const moves: TierRoleMove[] = [];
  for (const { mapping, tier } of orphans) {
    const target = next.find((candidate) => candidate.tier === tier.tier && !taken.has(candidate.key));
    if (!target) continue;
    taken.add(target.key);
    moves.push({ from: mapping.tierKey, to: target.key, roleId: mapping.roleId });
  }
  return moves;
}

export type LadderImpact = {
  total: number;
  /** Membres qui changeraient de palier avec l'échelle proposée. */
  changed: number;
  /** Nombre de membres par palier, dans l'ordre de l'échelle. */
  distribution: number[];
};

// ---------------------------------------------------------------------------
// Attribution en masse
// ---------------------------------------------------------------------------

type TierRoleSyncJob = {
  members: Array<{ userId: string; rp: number }>;
  startedAt: number;
  done: number;
  updated: number;
  /** Membres dont Discord a refusé au moins une écriture. */
  failed: number;
  /** Fin de la passe : l'expiration du bilan part de là, pas du lancement. */
  finishedAt: number | null;
  running: boolean;
  stopping: boolean;
};

const syncJobs = new Map<string, TierRoleSyncJob>();

/**
 * Attribue à chaque membre classé le rôle de son palier, ou aux seuls
 * `userIds` quand ils sont donnés.
 *
 * Détaché de la requête : sur un serveur peuplé, la passe prend des minutes au
 * rythme imposé par l'API Discord. Le dashboard suit l'avancement par
 * `getTierRoleSyncStatus`, comme pour le rangement des rôles de niveau.
 */
export async function startTierRoleSync(
  guildId: string,
  client: Client,
  options: { userIds?: string[] } = {},
): Promise<{ started: boolean; pending: number; error?: string }> {
  const existing = syncJobs.get(guildId);
  if (existing?.running) return { started: false, pending: existing.members.length };

  const config = await getRankedConfigSafe(guildId);
  if (!config?.tierRolesEnabled) return { started: false, pending: 0, error: 'tier_roles_disabled' };

  const mappings = await getTierRoles(guildId);
  if (mappings.length === 0) return { started: false, pending: 0, error: 'no_tier_roles' };

  const discordGuild = client.guilds.cache.get(guildId)
    || await client.guilds.fetch(guildId).catch(() => null);
  if (!discordGuild) return { started: false, pending: 0, error: 'guild_unavailable' };

  const me = discordGuild.members.me ?? await discordGuild.members.fetchMe().catch(() => null);
  if (!me?.permissions.has(PermissionFlagsBits.ManageRoles)) {
    return { started: false, pending: 0, error: 'missing_manage_roles' };
  }

  if (options.userIds?.length === 0) return { started: false, pending: 0, error: 'no_members' };

  const members = await prismaRead.rankedMember.findMany({
    // La passe complète s'en tient aux membres classés (RP > 0), ceux que le
    // dashboard compte et annonce avant de la lancer. Une liste explicite est
    // prise telle quelle : après une remise à zéro de saison, tous sont à 0.
    where: options.userIds
      ? { guildId, userId: { in: options.userIds } }
      : { guildId, rp: { gt: 0 } },
    select: { userId: true, rp: true },
    orderBy: { rp: 'desc' },
  });
  if (members.length === 0) return { started: false, pending: 0, error: 'no_members' };

  const job: TierRoleSyncJob = {
    members,
    startedAt: Date.now(),
    done: 0,
    updated: 0,
    failed: 0,
    finishedAt: null,
    running: true,
    stopping: false,
  };
  syncJobs.set(guildId, job);

  void runTierRoleSync(guildId, discordGuild, job);
  return { started: true, pending: members.length };
}

async function runTierRoleSync(guildId: string, discordGuild: DiscordGuild, job: TierRoleSyncJob): Promise<void> {
  try {
    const [config, ladder, mappings] = await Promise.all([
      getRankedConfigSafe(guildId),
      getGuildLadder(guildId),
      getTierRoles(guildId),
    ]);
    const roleOf = new Map(mappings.map((mapping) => [mapping.tierKey, mapping.roleId]));
    const managed = mappings.map((mapping) => mapping.roleId);
    const exclusive = config?.tierRolesExclusive !== false;

    logger.info(LOG_TAG, `Attribution des rôles de palier sur ${guildId} : ${job.members.length} membres.`);

    for (let index = job.done; index < job.members.length; index++) {
      if (job.stopping) {
        logger.info(LOG_TAG, `Attribution interrompue sur ${guildId} après ${job.done} membres.`);
        break;
      }

      const entry = job.members[index];
      const member = await discordGuild.members.fetch(entry.userId).catch(() => null);
      let outcome: TierRoleWriteOutcome = 'unchanged';

      if (member) {
        const tier = ladder[rankedTierIndex(entry.rp, ladder)];
        outcome = await applyMemberTierRoles(member, roleOf.get(tier.key) ?? null, managed, exclusive);
        if (outcome === 'updated') job.updated++;
        if (outcome === 'failed') job.failed++;
      }

      job.done++;
      // Un membre déjà en règle n'a coûté aucune écriture : la longue pause est
      // réservée à ceux pour qui une écriture est partie, réussie ou non, sinon
      // une guilde déjà à jour mettrait des heures à se relire.
      await new Promise((resolve) => setTimeout(resolve, outcome === 'unchanged' ? 60 : SYNC_PAUSE_MS));
    }

    if (!job.stopping) {
      logger.info(LOG_TAG, `Attribution terminée sur ${guildId} : ${job.updated} membres modifiés, ${job.failed} en échec.`);
    }
  } catch (err) {
    logger.error(LOG_TAG, `Attribution des rôles de palier interrompue sur ${guildId}:`, err);
  } finally {
    // La passe reste en mémoire pour son bilan ; `getTierRoleSyncStatus` la
    // retire passé `SYNC_TTL_MS`, et une nouvelle passe la remplace.
    job.running = false;
    job.stopping = false;
    job.finishedAt = Date.now();
  }
}
