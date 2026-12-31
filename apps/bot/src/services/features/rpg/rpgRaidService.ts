/**
 * Raid hebdomadaire : cycle de vie, assauts et récompenses.
 *
 * Chaque équipe affronte **sa propre instance** du boss, dont la réserve de points de vie
 * suit son effectif. Une réserve unique partagée par tout le serveur laisserait les petites
 * équipes sans rien à frapper, et ferait du raid une course au clic plutôt qu'une épreuve
 * comparable d'une équipe à l'autre.
 *
 * Les instances sont créées au premier assaut d'une équipe et non à l'ouverture : compter
 * l'effectif de chaque clan coûte un `members.fetch()` du serveur, qu'il serait absurde de
 * payer pour des équipes qui ne viendront jamais.
 */

import type { Prisma } from '@prisma/client';
import prisma from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';
import { getOrCreateEconomyConfig } from '../economyService.js';
import { buildSeedBoss, RAID_BOSSES } from './rpgRaidContent.js';
import {
  asRaidTeamMode,
  clampInt,
  normalizeRaidBossInput,
  parseRaidSpells,
  RAID_ASSAULTS_RANGE,
  RAID_BOUGHT_ASSAULTS_RANGE,
  RAID_CLAN_POINTS_RANGE,
  RAID_CONSOLATION_RANGE,
  RAID_DURATION_RANGE,
  RAID_ENERGY_RANGE,
  RAID_HEALTH_BOUND_RANGE,
  DEFAULT_RAID_HEALTH_CAP,
  DEFAULT_RAID_HEALTH_FLOOR,
  DEFAULT_RAID_HEALTH_PER_MEMBER,
  RAID_HEALTH_PER_MEMBER_RANGE,
  RAID_REWARD_RANGE,
  type RaidBossInput,
} from './rpgRaidPolicy.js';
import { UserFacingError } from '../../../utils/userFacingError.js';

type EconomyConfig = Awaited<ReturnType<typeof getOrCreateEconomyConfig>>;

export class RaidError extends UserFacingError {
  constructor(message: string, readonly status: number = 400) {
    super(message);
    this.name = 'RaidError';
  }
}

// ── Catalogue de boss du serveur ──────────────────────────────────────────

/**
 * Dépose les boss livrés de base qui manquent encore au serveur.
 *
 * Seuls les noms absents sont ajoutés, comme le fait le seed du bestiaire : un serveur qui
 * a supprimé ou réécrit un boss ne doit pas le voir revenir à chaque redémarrage, mais un
 * boss ajouté au catalogue plus tard doit lui parvenir.
 */
export async function seedGuildRaidBosses(guildId: string): Promise<number> {
  const existing = await prisma.rpgRaidBoss.findMany({ where: { guildId }, select: { name: true } });
  const known = new Set(existing.map((boss) => boss.name));
  const missing = RAID_BOSSES.filter((boss) => !known.has(boss.name));
  if (missing.length === 0) return 0;

  await prisma.rpgRaidBoss.createMany({
    data: missing.map((seed) => {
      const boss = buildSeedBoss(seed);
      return {
        guildId,
        name: boss.name,
        description: boss.description,
        emoji: boss.emoji,
        level: boss.level,
        attack: boss.attack,
        defense: boss.defense,
        speed: boss.speed,
        spells: boss.spells as unknown as Prisma.InputJsonValue,
      };
    }),
    skipDuplicates: true,
  });

  return missing.length;
}

export async function listGuildRaidBosses(guildId: string) {
  const bosses = await prisma.rpgRaidBoss.findMany({
    where: { guildId },
    orderBy: [{ level: 'asc' }, { name: 'asc' }],
  });
  return bosses.map((boss) => ({ ...boss, spells: parseRaidSpells(boss.spells) }));
}

export async function saveGuildRaidBoss(guildId: string, input: RaidBossInput, bossId?: string) {
  const normalized = normalizeRaidBossInput(input);
  if (!normalized.ok) throw new RaidError(normalized.error, 400);
  const data = normalized.value;

  const twin = await prisma.rpgRaidBoss.findFirst({
    where: { guildId, name: data.name, ...(bossId ? { NOT: { id: bossId } } : {}) },
    select: { id: true },
  });
  if (twin) throw new RaidError(`Un boss de raid se nomme déjà « ${data.name} ».`, 409);

  const payload = {
    name: data.name,
    description: data.description,
    emoji: data.emoji,
    level: data.level,
    attack: data.attack,
    defense: data.defense,
    speed: data.speed,
    spells: data.spells as unknown as Prisma.InputJsonValue,
    enabled: data.enabled,
  };

  if (!bossId) {
    return { boss: await prisma.rpgRaidBoss.create({ data: { guildId, ...payload } }), created: true };
  }

  const existing = await prisma.rpgRaidBoss.findUnique({ where: { id: bossId }, select: { guildId: true, name: true } });
  if (!existing) throw new RaidError('Boss de raid introuvable.', 404);
  if ((existing.guildId !== guildId && !(await prisma.rpgRaidBoss.findFirst({ where: { id: bossId, guildId }, select: { id: true } })))) throw new RaidError('Ce boss appartient à un autre serveur.', 403);

  const boss = await prisma.rpgRaidBoss.update({ where: { id: bossId }, data: payload });

  // Le boss fixé est désigné par son nom : sans ce suivi, renommer la fiche choisie faisait
  // silencieusement retomber le raid sur le tirage au sort, et le sélecteur du dashboard
  // n'affichait plus aucun choix.
  if (existing.name !== boss.name) {
    await prisma.economyConfig.updateMany({
      where: { guildId, raidBossName: existing.name },
      data: { raidBossName: boss.name },
    });
  }

  return { boss, created: false };
}

export async function deleteGuildRaidBoss(guildId: string, bossId: string) {
  const existing = await prisma.rpgRaidBoss.findUnique({ where: { id: bossId }, select: { guildId: true, name: true } });
  if (!existing) throw new RaidError('Boss de raid introuvable.', 404);
  if ((existing.guildId !== guildId && !(await prisma.rpgRaidBoss.findFirst({ where: { id: bossId, guildId }, select: { id: true } })))) throw new RaidError('Ce boss appartient à un autre serveur.', 403);

  // Les raids passés gardent leur instantané : la relation est mise à null, pas en cascade,
  // pour qu'un palmarès ne disparaisse pas avec la fiche qui l'a produit.
  await prisma.rpgRaidBoss.delete({ where: { id: bossId } });

  // Un boss fixé qui n'existe plus laisserait le sélecteur du dashboard sur un choix vide,
  // et le raid sur un tirage au sort que rien n'annonce.
  await prisma.economyConfig.updateMany({
    where: { guildId, raidBossName: existing.name },
    data: { raidBossName: null },
  });

  return { name: existing.name };
}

// ── Planification ─────────────────────────────────────────────────────────

export async function getOpenRaid(guildId: string) {
  return prisma.rpgRaid.findFirst({
    where: { guildId, status: 'OPEN' },
    orderBy: { opensAt: 'desc' },
  });
}

export async function getScheduledRaid(guildId: string) {
  return prisma.rpgRaid.findFirst({
    where: { guildId, status: 'SCHEDULED' },
    orderBy: { opensAt: 'asc' },
  });
}

/** État du raid tel que le panneau `/rpg` et le dashboard doivent l'afficher. */
export async function getRaidState(guildId: string, knownConfig?: EconomyConfig) {
  const [config, open, scheduled] = await Promise.all([
    knownConfig ?? getOrCreateEconomyConfig(guildId),
    getOpenRaid(guildId),
    getScheduledRaid(guildId),
  ]);

  return {
    enabled: config.enabled && config.raidEnabled,
    teamMode: asRaidTeamMode(config.raidTeamMode),
    open,
    nextOpensAt: scheduled?.opensAt ?? null,
  };
}

/**
 * Choisit le boss du prochain raid.
 *
 * Un nom fixé qui ne correspond plus à rien - fiche renommée ou supprimée - ne doit pas
 * empêcher le raid d'ouvrir : on retombe alors sur le tirage au sort, faute de quoi le
 * serveur perdrait ses raids sans le moindre signal.
 */
async function pickRaidBoss(guildId: string, config: EconomyConfig) {
  const bosses = await prisma.rpgRaidBoss.findMany({ where: { guildId, enabled: true } });
  if (bosses.length === 0) return null;

  if (config.raidBossName) {
    const chosen = bosses.find((boss) => boss.name === config.raidBossName);
    if (chosen) return chosen;
  }

  return bosses[Math.floor(Math.random() * bosses.length)];
}

type RaidBossRow = Awaited<ReturnType<typeof pickRaidBoss>>;

/** Caractéristiques recopiées sur le raid, qui les porte ensuite pour son compte. */
function bossSnapshot(boss: NonNullable<RaidBossRow>) {
  return {
    bossId: boss.id,
    bossName: boss.name,
    bossEmoji: boss.emoji,
    bossLevel: boss.level,
    bossAttack: boss.attack,
    bossDefense: boss.defense,
    bossSpeed: boss.speed,
    bossSpells: parseRaidSpells(boss.spells) as unknown as Prisma.InputJsonValue,
  };
}

/**
 * Remet la fenêtre en attente sur le boss que le serveur a choisi.
 *
 * Une fenêtre est planifiée jusqu'à une semaine à l'avance, avec l'instantané du boss tiré à
 * ce moment-là. Sans cette reprise, choisir un boss dans le dashboard ne changeait rien avant
 * le raid *suivant* : la semaine en cours continuait d'annoncer l'ancien, et le réglage
 * passait pour cassé.
 *
 * Ne s'appelle que sur une action explicite de l'administrateur - jamais depuis le cycle -
 * pour qu'un serveur sans boss fixé ne voie pas son tirage rejoué à chaque enregistrement.
 */
export async function resyncScheduledRaidBoss(guildId: string, config: EconomyConfig): Promise<void> {
  const scheduled = await getScheduledRaid(guildId);
  if (!scheduled) return;

  const boss = await resolveScheduledBoss(guildId, config, scheduled.bossId);
  if (!boss) return;

  const snapshot = bossSnapshot(boss);

  // Les sorts se comparent relus des deux côtés : l'instantané en base peut avoir été écrit
  // par une version antérieure du catalogue, et son JSON brut différerait d'une fiche qui
  // n'a pourtant pas bougé.
  const unchanged = boss.id === scheduled.bossId
    && snapshot.bossName === scheduled.bossName
    && snapshot.bossEmoji === scheduled.bossEmoji
    && snapshot.bossLevel === scheduled.bossLevel
    && snapshot.bossAttack === scheduled.bossAttack
    && snapshot.bossDefense === scheduled.bossDefense
    && snapshot.bossSpeed === scheduled.bossSpeed
    && JSON.stringify(snapshot.bossSpells) === JSON.stringify(parseRaidSpells(scheduled.bossSpells));
  if (unchanged) return;

  await prisma.rpgRaid.updateMany({
    where: { id: scheduled.id, status: 'SCHEDULED' },
    data: snapshot,
  });
}

/**
 * Boss que devrait porter la fenêtre en attente.
 *
 * Le nom fixé prime. À défaut, la fiche déjà tirée est relue plutôt que tirée de nouveau : le
 * tirage a déjà eu lieu et le dashboard l'annonce, seules ses caractéristiques doivent suivre
 * une retouche. Un nouveau tirage n'a lieu que si cette fiche a disparu ou a été désactivée.
 */
async function resolveScheduledBoss(guildId: string, config: EconomyConfig, currentBossId: string | null) {
  if (config.raidBossName) {
    const fixed = await prisma.rpgRaidBoss.findFirst({
      where: { guildId, name: config.raidBossName, enabled: true },
    });
    if (fixed) return fixed;
  }

  if (currentBossId) {
    const current = await prisma.rpgRaidBoss.findFirst({
      where: { id: currentBossId, guildId, enabled: true },
    });
    if (current) return current;
  }

  return pickRaidBoss(guildId, config);
}

/**
 * Réglages chiffrés d'une fenêtre, relus sur la configuration du serveur.
 *
 * Ils sont recopiés sur le raid à chaque écriture - planification, ouverture, lancement
 * manuel - et non lus en direct pendant la fenêtre : une équipe qui frappe en premier et
 * une qui frappe le lendemain doivent courir la même épreuve, pour les mêmes récompenses.
 */
function raidSettings(config: EconomyConfig) {
  return {
    teamMode: asRaidTeamMode(config.raidTeamMode),
    healthPerMember: clampInt(config.raidHealthPerMember, RAID_HEALTH_PER_MEMBER_RANGE, DEFAULT_RAID_HEALTH_PER_MEMBER),
    healthFloor: clampInt(config.raidHealthFloor, RAID_HEALTH_BOUND_RANGE, DEFAULT_RAID_HEALTH_FLOOR),
    healthCap: clampInt(config.raidHealthCap, RAID_HEALTH_BOUND_RANGE, DEFAULT_RAID_HEALTH_CAP),
    assaultsPerMember: clampInt(config.raidAssaultsPerMember, RAID_ASSAULTS_RANGE, 3),
    boughtAssaultsMax: clampInt(config.raidBoughtAssaultsMax, RAID_BOUGHT_ASSAULTS_RANGE, 3),
    consolationShare: clampInt(config.raidConsolationShare, RAID_CONSOLATION_RANGE, 25),
    energyCost: clampInt(config.raidEnergyCost, RAID_ENERGY_RANGE, 25),
    xpReward: clampInt(config.raidXpReward, RAID_REWARD_RANGE, 60),
    coinReward: clampInt(config.raidCoinReward, RAID_REWARD_RANGE, 45),
    clanPoints: clampInt(config.raidClanPoints, RAID_CLAN_POINTS_RANGE, 6),
    announceChannelId: config.raidChannelId,
  };
}

/**
 * Ouvre un raid sur-le-champ, sans attendre le jour réglé.
 *
 * Une fenêtre déjà en attente est reprise plutôt que doublée : deux raids ouverts en même
 * temps donneraient deux instances à la même équipe, et les récompenses de la semaine
 * seraient versées deux fois.
 */
export async function startRaidNow(guildId: string, config: EconomyConfig): Promise<{ id: string }> {
  if (!config.enabled || !config.raidEnabled) throw new RaidError("Le raid n'est pas activé sur ce serveur.", 403);

  const open = await getOpenRaid(guildId);
  if (open) throw new RaidError('Un raid est déjà en cours.', 409);

  const opensAt = new Date();
  const closesAt = new Date(
    opensAt.getTime() + clampInt(config.raidDurationHours, RAID_DURATION_RANGE, 24) * 60 * 60 * 1000,
  );

  const scheduled = await getScheduledRaid(guildId);
  if (scheduled) {
    // Le boss de la fenêtre en attente est conservé : il a déjà été tiré, et en changer au
    // dernier moment ferait mentir ce que le dashboard annonçait. Les réglages chiffrés,
    // eux, sont relus comme à toute ouverture.
    await prisma.rpgRaid.update({
      where: { id: scheduled.id },
      data: { status: 'OPEN', opensAt, closesAt, ...raidSettings(config) },
    });
    return { id: scheduled.id };
  }

  return createRaid(guildId, config, { status: 'OPEN', window: { opensAt, closesAt } });
}

/** Écrit un raid, avec l'instantané du boss tiré au moment de l'écriture. */
async function createRaid(
  guildId: string,
  config: EconomyConfig,
  options: { status: 'SCHEDULED' | 'OPEN'; window: { opensAt: Date; closesAt: Date } },
): Promise<{ id: string }> {
  await seedGuildRaidBosses(guildId);
  const boss = await pickRaidBoss(guildId, config);
  if (!boss) {
    if (options.status === 'OPEN') {
      throw new RaidError("Aucun boss de raid actif : ajoutez-en un avant de lancer un raid.", 409);
    }
    logger.warn('RpgRaid', `Aucun boss de raid actif pour ${guildId} : planification impossible.`);
    return { id: '' };
  }

  const window = options.window;
  return prisma.rpgRaid.create({
    select: { id: true },
    data: {
      guildId,
      status: options.status,
      // Les caractéristiques sont recopiées dès la planification : modifier la fiche ou
      // appliquer un palier de difficulté en pleine fenêtre changerait l'épreuve en cours
      // de route, et les équipes qui ont frappé en premier n'auraient pas couru la même.
      // Une fenêtre encore en attente, elle, se laisse reprendre : voir `resyncScheduledRaidBoss`.
      ...bossSnapshot(boss),
      ...raidSettings(config),
      opensAt: window.opensAt,
      closesAt: window.closesAt,
    },
  });
}

// ── Cycle ─────────────────────────────────────────────────────────────────

/** Durée pendant laquelle le bilan du dernier raid s'affiche sur la page publique. */
export const RAID_RECAP_PUBLIC_WINDOW_MS = 24 * 60 * 60 * 1000;

/**
 * Bilan du dernier raid clos.
 *
 * Un raid terminé disparaissait sans laisser de trace : le serveur n'avait plus de quoi
 * commenter sa semaine, alors que tout - équipes, dégâts, coups de grâce - est en base.
 *
 * Les deux pages ne le gardent pas aussi longtemps, et c'est voulu. La page publique
 * l'affiche une journée : c'est une nouvelle, elle se périme. Le dashboard le garde jusqu'à
 * l'ouverture du raid suivant, parce qu'il sert à autre chose - regarder ce qu'a donné la
 * dernière fenêtre avant d'ajuster les réglages de la prochaine.
 */
export async function getRaidRecap(guildId: string, maxAgeMs?: number) {
  const raid = await prisma.rpgRaid.findFirst({
    where: {
      guildId,
      status: 'RESOLVED',
      ...(maxAgeMs === undefined ? {} : { resolvedAt: { gte: new Date(Date.now() - maxAgeMs) } }),
    },
    orderBy: { resolvedAt: 'desc' },
  });
  if (!raid) return null;

  const [teams, damage] = await Promise.all([
    listRaidTeams(raid.id),
    prisma.rpgRaidAssault.groupBy({
      by: ['userId'],
      where: { team: { raidId: raid.id } },
      _sum: { damage: true },
      _count: { _all: true },
      orderBy: { _sum: { damage: 'desc' } },
      take: 10,
    }),
  ]);

  return {
    raid,
    teams,
    strikers: damage.map((row) => ({
      userId: row.userId,
      damage: row._sum.damage ?? 0,
      assaults: row._count._all,
    })),
  };
}

/**
 * Raids clos, du plus récent au plus ancien.
 *
 * Le bilan seul ne tient qu'un temps, et l'onglet se retrouvait vide dès qu'il expirait :
 * plus rien ne disait ce qu'avaient donné les semaines passées, alors que chaque fenêtre
 * garde ses équipes et ses dégâts en base. L'historique ne périme pas, lui.
 */
export async function listRaidHistory(guildId: string, limit = 8) {
  const raids = await prisma.rpgRaid.findMany({
    where: { guildId, status: 'RESOLVED' },
    orderBy: { resolvedAt: 'desc' },
    take: limit,
    include: {
      teams: {
        select: { teamName: true, defeatedAt: true, remainingHealth: true, totalHealth: true },
        orderBy: [{ remainingHealth: 'asc' }, { teamName: 'asc' }],
      },
    },
  });

  return raids.map((raid) => ({
    id: raid.id,
    bossName: raid.bossName,
    bossEmoji: raid.bossEmoji,
    bossLevel: raid.bossLevel,
    opensAt: raid.opensAt,
    resolvedAt: raid.resolvedAt,
    teams: raid.teams.map((team) => ({
      teamName: team.teamName,
      totalHealth: team.totalHealth,
      remainingHealth: team.remainingHealth,
      defeated: team.defeatedAt !== null,
    })),
  }));
}

/** Classement des équipes d'un raid, la mieux avancée en premier. */
export async function listRaidTeams(raidId: string) {
  const teams = await prisma.rpgRaidTeam.findMany({
    where: { raidId },
    orderBy: [{ remainingHealth: 'asc' }, { teamName: 'asc' }],
    include: { _count: { select: { assaults: true } } },
  });
  return teams;
}
