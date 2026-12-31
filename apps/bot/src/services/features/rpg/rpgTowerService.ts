/**
 * La Tour : accès base du mode roguelite.
 *
 * Le profil Tour est distinct du profil RPG. Une partie vit en base et chaque action est
 * écrite sous condition de version : deux clics sur le même bouton ne jouent qu'un tour, et
 * un vieux message ne peut rien rejouer. Rien de ce que la partie contient (stats, objets,
 * or, bénédictions) ne rejoint le profil RPG ; seuls les éclats restent, et ce qu'ils achètent.
 */

import { type Client } from 'discord.js';
import { Prisma, type RpgTowerReward } from '@prisma/client';
import prisma from '../../../utils/db.js';
import { upsertRetryingRace } from '../../../utils/upsertRetry.js';
import { resolveGuildLocale } from '../../../utils/i18n.js';
import { resolveGuildTimezone } from '../../../utils/timezone.js';
import * as m from '../../../lib/paraglide/messages.js';
import { seedDefaultMonsters } from '../combatService.js';
import { listGuildMonsters } from './rpgBestiaryService.js';
import { assertGuildTitle } from './rpgTitleService.js';
import { assertFirstKillRole } from './rpgFirstKillService.js';
import { type TowerState } from './rpgTowerEngine.js';
import {
  TOWER_DEFAULTS,
  TOWER_REWARDS_PER_GUILD_MAX,
  normalizeTowerReward,
  normalizeTowerSettings,
  parseTowerUpgrades,
  towerDayKey,
  type TowerSettings,
} from './rpgTowerPolicy.js';
import {
  TOWER_FLOORS_MAX,
  TOWER_MAP_ROOMS_MAX,
  TOWER_MAP_SIZE,
  entryRooms,
  floorLayout,
  normalizeTowerFloors,
  normalizeTowerLayout,
  readTowerFloorsCached,
  roomNeighbors,
  startRoom,
  towerCardTags,
  towerFloorLabel,
  towerLayoutKey,
  resolveTowerTheme,
  towerLayoutHasFog,
  visibleRooms,
  type TowerLayout,
} from './rpgTowerMap.js';
import { renderTowerImage } from './rpgTowerRender.js';
import { UserFacingError } from '../../../utils/userFacingError.js';

export class TowerError extends UserFacingError {
  constructor(message: string, readonly status: number) {
    super(message);
    this.name = 'TowerError';
  }
}

export type TowerConfigView = TowerSettings & {
  seasonStartedAt: Date;
  /** Étages dessinés dans l'ordre de la montée, relus et validés ; vide si aucun ne passe. */
  floors: TowerLayout[];
  /** Réserve d'or de la source commune. */
  fountainGold: number;
};

// ─────────────────────────────────────────────────────────────
// Lecture
// ─────────────────────────────────────────────────────────────

export async function getTowerConfig(guildId: string): Promise<TowerConfigView> {
  // Sans les étages : ils ne sont relus que s'ils ont changé, voir `readFloors`.
  const row = await prisma.rpgTowerConfig.findUnique({ where: { guildId }, omit: { layouts: true, layout: true } });
  if (!row) return { ...TOWER_DEFAULTS, seasonStartedAt: new Date(0), floors: [], fountainGold: 0 };
  const normalized = normalizeTowerSettings(row as unknown as Record<string, unknown>);
  const settings = normalized.ok ? normalized.value : TOWER_DEFAULTS;
  return {
    ...settings,
    enabled: row.enabled,
    seasonStartedAt: row.seasonStartedAt,
    floors: await readFloors(guildId, row.floorsUpdatedAt),
    fountainGold: row.fountainGold,
  };
}

/**
 * Étages enregistrés. Un étage qui ne passe plus la validation est écarté plutôt que de
 * fermer toute la tour ; l'ancienne carte unique, d'avant les étages, sert de premier étage.
 */
function readFloors(guildId: string, updatedAt: Date): Promise<TowerLayout[]> {
  return readTowerFloorsCached(`tower:${guildId}`, updatedAt, async () => {
    const row = await prisma.rpgTowerConfig.findUnique({ where: { guildId }, select: { layouts: true, layout: true } });
    if (!row) return [];
    return Array.isArray(row.layouts) && row.layouts.length > 0 ? row.layouts : row.layout ? [row.layout] : [];
  });
}

export async function getOrCreateTowerProfile(guildId: string, userId: string) {
  return upsertRetryingRace(() => prisma.rpgTowerProfile.upsert({
    where: { guildId_userId: { guildId, userId } },
    update: {},
    create: { guildId, userId },
  }));
}

/** Créatures proposées au dashboard pour les salles qui imposent la leur. */
export async function listTowerFoeChoices(guildId: string) {
  await seedDefaultMonsters();
  const monsters = await listGuildMonsters(guildId, { includeDisabled: true });
  return monsters.map((monster) => ({ name: monster.name, emoji: monster.emoji, isBoss: monster.isBoss, enabled: monster.enabled }));
}

function parseState(value: Prisma.JsonValue): TowerState {
  return value as unknown as TowerState;
}

// ─────────────────────────────────────────────────────────────
// Partie
// ─────────────────────────────────────────────────────────────

/** Objet du catalogue désigné par son nom : celui du serveur l'emporte sur le livré du même nom. */
async function findGuildItem(client: Prisma.TransactionClient, guildId: string, name: string) {
  const items = await client.rpgItem.findMany({
    where: { name, OR: [{ guildId: null }, { guildId }] },
    select: { id: true, emoji: true, guildId: true },
  });
  return items.find((candidate) => candidate.guildId !== null) ?? items[0] ?? null;
}

// ─────────────────────────────────────────────────────────────
// Boutique, améliorations, classement
// ─────────────────────────────────────────────────────────────

export async function getTowerLeaderboard(guildId: string, limit = 10) {
  return prisma.rpgTowerProfile.findMany({
    where: { guildId, bestFloor: { gt: 0 } },
    orderBy: [{ bestFloor: 'desc' }, { bestRooms: 'desc' }, { bestFloorAt: 'asc' }],
    take: limit,
    select: { userId: true, bestFloor: true, bestRooms: true, bestFloorAt: true, totalRuns: true },
  });
}

/** Jour en cours de l'ascension du jour, dans le fuseau du serveur. */
export async function currentTowerDay(guildId: string, now = new Date()): Promise<string> {
  return towerDayKey(now, await resolveGuildTimezone(guildId));
}

/** Classement de l'ascension du jour : étages, puis salles explorées, puis le plus tôt fini. */
export async function getTowerDailyLeaderboard(guildId: string, dayKey?: string, limit = 10) {
  return prisma.rpgTowerRun.findMany({
    where: { guildId, mode: 'DAILY', dailyKey: dayKey ?? await currentTowerDay(guildId), status: { not: 'ACTIVE' } },
    orderBy: [{ floorsCleared: 'desc' }, { roomsExplored: 'desc' }, { endedAt: 'asc' }],
    take: limit,
    select: { userId: true, floorsCleared: true, roomsExplored: true, status: true, endedAt: true },
  });
}

/**
 * Ce que disent les parties terminées : étage moyen, part des morts, monstres qui tuent le
 * plus et étage où l'on tombe le plus. De quoi repérer un étage ou un monstre mal réglé.
 * Un étage à variantes est départagé par variante (« 3-E ») : la carte de la mort est
 * reconnue à son empreinte, tant qu'elle n'a pas été redessinée depuis.
 */
export async function getTowerInsights(guildId: string, floors: readonly TowerLayout[]) {
  const finished = { guildId, mode: 'CLASSIC', status: { in: ['DEAD', 'LEFT'] } };
  const [totals, deaths, killers, deathRows] = await Promise.all([
    prisma.rpgTowerRun.aggregate({ where: finished, _avg: { floorsCleared: true }, _count: { _all: true } }),
    prisma.rpgTowerRun.count({ where: { guildId, mode: 'CLASSIC', status: 'DEAD' } }),
    prisma.rpgTowerRun.groupBy({
      by: ['killedBy'],
      where: { guildId, mode: 'CLASSIC', status: 'DEAD', killedBy: { not: null } },
      _count: { _all: true },
      orderBy: { _count: { killedBy: 'desc' } },
      take: 3,
    }),
    prisma.rpgTowerRun.groupBy({
      by: ['floor', 'deathFloorKey'],
      where: { guildId, mode: 'CLASSIC', status: 'DEAD' },
      _count: { _all: true },
    }),
  ]);
  const count = totals._count._all;

  const tags = towerCardTags(floors);
  const cardByKey = new Map(floors.map((layout, index) => [towerLayoutKey(layout), index]));
  const byLabel = new Map<string, { floor: number; variant: string; label: string; name: string; deaths: number }>();
  for (const row of deathRows) {
    const card = row.deathFloorKey ? cardByKey.get(row.deathFloorKey) : undefined;
    const variant = card === undefined ? '' : tags[card].variant;
    const label = towerFloorLabel(row.floor, variant);
    const entry = byLabel.get(label) ?? { floor: row.floor, variant, label, name: card === undefined ? '' : floors[card].name, deaths: 0 };
    entry.deaths += row._count._all;
    byLabel.set(label, entry);
  }
  const deadliest = [...byLabel.values()].sort((a, b) => b.deaths - a.deaths || a.floor - b.floor)[0] ?? null;
  const cards = await getTowerCardStats(guildId, floors);
  return {
    finishedRuns: count,
    averageFloor: Math.round((totals._avg.floorsCleared ?? 0) * 10) / 10,
    deathRate: count > 0 ? Math.round((deaths / count) * 100) : 0,
    topKillers: killers.map((row) => ({ name: row.killedBy ?? '', deaths: row._count._all })),
    deadliestFloor: deadliest,
    cards,
  };
}

/** Bilan d'une carte dessinée sur les vraies parties, variantes à part. */
export type TowerCardStats = {
  index: number;
  floor: number;
  variant: string;
  /** Chance d'être tirée entre les variantes de son étage, en pourcentage. */
  chance: number;
  name: string;
  arrivals: number;
  cleared: number;
  deaths: number;
  left: number;
};

/**
 * Arrivées, passages, morts et départs sur chaque carte dessinée, tirés des parties closes de
 * la Tour classique. Une carte se reconnaît à son empreinte : redessinée, elle repart de zéro,
 * comme la carte des morts. L'étage où une partie s'arrête est le dernier de sa liste.
 */
async function getTowerCardStats(guildId: string, floors: readonly TowerLayout[]): Promise<TowerCardStats[]> {
  if (floors.length === 0) return [];
  const keys = [...new Set(floors.map((layout) => towerLayoutKey(layout)))];
  const [arrivals, endings] = await Promise.all([
    prisma.$queryRaw<{ key: string; runs: number }[]>`
      SELECT k AS "key", COUNT(*)::int AS "runs"
      FROM "rpg_tower_runs", unnest("floorKeys") AS k
      WHERE "guildId" = ${guildId} AND "mode" = 'CLASSIC' AND "status" IN ('DEAD', 'LEFT') AND k = ANY(${keys})
      GROUP BY k`,
    prisma.$queryRaw<{ key: string; status: string; runs: number }[]>`
      SELECT "floorKeys"[cardinality("floorKeys")] AS "key", "status", COUNT(*)::int AS "runs"
      FROM "rpg_tower_runs"
      WHERE "guildId" = ${guildId} AND "mode" = 'CLASSIC' AND "status" IN ('DEAD', 'LEFT')
        AND cardinality("floorKeys") > 0 AND "floorKeys"[cardinality("floorKeys")] = ANY(${keys})
      GROUP BY 1, 2`,
  ]);
  const arrived = new Map(arrivals.map((row) => [row.key, row.runs]));
  const ended = (key: string, status: string) => endings.find((row) => row.key === key && row.status === status)?.runs ?? 0;
  const tags = towerCardTags(floors);
  return floors.map((layout, index) => {
    const key = towerLayoutKey(layout);
    const total = arrived.get(key) ?? 0;
    const deaths = ended(key, 'DEAD');
    const left = ended(key, 'LEFT');
    return { index, ...tags[index], name: layout.name, arrivals: total, cleared: Math.max(0, total - deaths - left), deaths, left };
  });
}

// ─────────────────────────────────────────────────────────────
// Fantômes
// ─────────────────────────────────────────────────────────────

/**
 * Carte des morts : pour chaque étage dessiné, par son empreinte, le nombre de morts par salle.
 * Seules comptent les morts d'un étage identique à celui enregistré.
 */
export async function getTowerDeathMap(guildId: string, floors: readonly TowerLayout[]): Promise<Record<string, Record<string, number>>> {
  const keys = [...new Set(floors.map((floor) => towerLayoutKey(floor)))];
  if (keys.length === 0) return {};
  const rows = await prisma.rpgTowerRun.groupBy({
    by: ['deathFloorKey', 'deathRoom'],
    where: { guildId, status: 'DEAD', deathFloorKey: { in: keys }, deathRoom: { not: null } },
    _count: { _all: true },
  });
  const map: Record<string, Record<string, number>> = {};
  for (const row of rows) {
    if (!row.deathFloorKey || !row.deathRoom) continue;
    (map[row.deathFloorKey] ??= {})[row.deathRoom] = row._count._all;
  }
  return map;
}

// ─────────────────────────────────────────────────────────────
// Dashboard
// ─────────────────────────────────────────────────────────────

export async function getTowerDashboard(guildId: string) {
  const [settings, rewards, players, runs, activeRuns, leaderboard, foes, daily] = await Promise.all([
    getTowerConfig(guildId),
    prisma.rpgTowerReward.findMany({ where: { guildId }, orderBy: [{ kind: 'asc' }, { floor: 'asc' }, { price: 'asc' }] }),
    prisma.rpgTowerProfile.count({ where: { guildId } }),
    prisma.rpgTowerRun.count({ where: { guildId } }),
    prisma.rpgTowerRun.count({ where: { guildId, status: 'ACTIVE' } }),
    getTowerLeaderboard(guildId, 10),
    listTowerFoeChoices(guildId),
    getTowerDailyLeaderboard(guildId),
  ]);
  const [deathMap, insights] = await Promise.all([getTowerDeathMap(guildId, settings.floors), getTowerInsights(guildId, settings.floors)]);
  return {
    settings,
    deathMap,
    rewards,
    foes,
    stats: { players, runs, activeRuns, bestFloor: leaderboard[0]?.bestFloor ?? 0 },
    insights,
    leaderboard,
    daily: { dayKey: await currentTowerDay(guildId), leaderboard: daily },
    limits: { rewardsMax: TOWER_REWARDS_PER_GUILD_MAX, mapSize: TOWER_MAP_SIZE, mapRoomsMax: TOWER_MAP_ROOMS_MAX, floorsMax: TOWER_FLOORS_MAX },
  };
}

export async function saveTowerSettings(guildId: string, input: Record<string, unknown>): Promise<TowerConfigView> {
  const normalized = normalizeTowerSettings(input);
  if (!normalized.ok) throw new TowerError(normalized.error, 400);
  const data = {
    ...normalized.value,
    upgrades: normalized.value.upgrades as unknown as Prisma.InputJsonValue,
    merchant: normalized.value.merchant as unknown as Prisma.InputJsonValue,
  };
  await prisma.rpgTowerConfig.upsert({
    where: { guildId },
    update: data,
    create: { guildId, ...data },
  });
  return getTowerConfig(guildId);
}

export async function saveTowerReward(
  client: Client,
  guildId: string,
  input: Record<string, unknown>,
  rewardId?: string,
): Promise<{ reward: RpgTowerReward; created: boolean }> {
  const normalized = normalizeTowerReward(input);
  if (!normalized.ok) throw new TowerError(normalized.error, 400);
  const data = normalized.value;

  await assertGuildTitle(guildId, data.titleId).catch((err: Error) => {
    throw new TowerError(err.message, 400);
  });
  await assertFirstKillRole(client, guildId, data.roleId).catch((err: Error) => {
    throw new TowerError(err.message, 400);
  });
  if (data.itemName && !(await findGuildItem(prisma, guildId, data.itemName))) {
    throw new TowerError(`L'objet « ${data.itemName} » n'existe pas dans le catalogue.`, 400);
  }

  if (!rewardId) {
    const count = await prisma.rpgTowerReward.count({ where: { guildId } });
    if (count >= TOWER_REWARDS_PER_GUILD_MAX) {
      throw new TowerError(`Un serveur ne peut pas avoir plus de ${TOWER_REWARDS_PER_GUILD_MAX} récompenses de Tour.`, 400);
    }
    return { reward: await prisma.rpgTowerReward.create({ data: { guildId, ...data } }), created: true };
  }

  const existing = await prisma.rpgTowerReward.findUnique({ where: { id: rewardId } });
  if (!existing || (existing.guildId !== guildId && !(await prisma.rpgTowerReward.findFirst({ where: { id: rewardId, guildId }, select: { id: true } })))) throw new TowerError('Récompense introuvable.', 404);
  return { reward: await prisma.rpgTowerReward.update({ where: { id: rewardId }, data }), created: false };
}

/**
 * Enregistre les étages dessinés, dans l'ordre de la montée. Un étage invalide fait refuser
 * le tout. Aucun étage : la Tour génère les siens. `layout` seul (une carte) reste accepté.
 * L'étage où se trouve un joueur garde sa carte ; les étages qu'il n'a pas atteints suivent
 * la tour enregistrée.
 */
export async function saveTowerFloors(guildId: string, input: { floors?: unknown; layout?: unknown }): Promise<TowerConfigView> {
  const raw = Array.isArray(input.floors)
    ? input.floors
    : input.layout !== null && input.layout !== undefined ? [input.layout] : [];
  const normalized = normalizeTowerFloors(raw);
  if (!normalized.ok) throw new TowerError(normalized.error, 400);

  const data = {
    // Les étages se jouent toujours : l'ancien interrupteur « carte jouée » n'a plus d'effet.
    layoutEnabled: true,
    layouts: normalized.value as unknown as Prisma.InputJsonValue,
    // L'ancienne carte unique ne sert plus qu'à relire les tours d'avant les étages.
    layout: Prisma.DbNull,
    floorsUpdatedAt: new Date(),
  };
  await prisma.rpgTowerConfig.upsert({ where: { guildId }, update: data, create: { guildId, ...data } });
  return getTowerConfig(guildId);
}

/**
 * Aperçu de l'image que verront les joueurs en arrivant sur un étage, pour l'éditeur du
 * dashboard. La carte envoyée n'a pas besoin d'être enregistrée ; elle doit être valide.
 */
export async function previewTowerFloor(guildId: string, input: { layout?: unknown; floor?: unknown }): Promise<string> {
  const normalized = normalizeTowerLayout(input.layout);
  if (!normalized.ok) throw new TowerError(normalized.error, 400);
  const layout = normalized.value;
  const floor = Math.max(1, Math.trunc(Number(input.floor) || 1));
  const [settings, locale] = await Promise.all([getTowerConfig(guildId), resolveGuildLocale(guildId)]);
  // Départ, ou la première entrée d'un étage à puits ou à entrées au choix.
  const start = startRoom(layout)!;
  const title = (n: number, name: string) => (name ? m.tower_floor_named({ floor: n, name }, { locale }) : m.tower_floor({ floor: n }, { locale }));
  const layoutOf = (n: number) => (n === floor ? layout : floorLayout(settings.floors, n));
  const ladder = [];
  for (let n = floor + 2; n >= Math.max(1, floor - 2); n--) {
    const at = layoutOf(n);
    ladder.push({
      label: title(n, at?.name ?? ''),
      status: n === floor ? 'current' as const : n > floor ? 'next' as const : 'done' as const,
      theme: resolveTowerTheme(at?.theme, n),
    });
  }
  // Ce que voit le joueur en arrivant : sous le brouillard, seulement l'entrée et ses voisines ;
  // devant des entrées au choix, seulement ces entrées, sans y être encore.
  const choices = entryRooms(layout).filter((room) => room.type === 'ENTRANCE').map((room) => room.id);
  const cleared = choices.length > 0 ? [] : [start.id];
  const visible = !towerLayoutHasFog(layout) ? null : choices.length > 0 ? new Set(choices) : visibleRooms(layout, start.id, cleared);
  const targets = choices.length > 0 ? choices : roomNeighbors(layout, start.id).map(({ room }) => room.id);
  const image = await renderTowerImage({
    kind: 'map',
    title: title(floor, layout.name),
    floor,
    layout,
    pos: start.id,
    cleared,
    targets,
    ladder,
    visible: visible ? [...visible] : null,
  });
  if (!image) throw new TowerError('Le rendu de l\'aperçu a échoué.', 500);
  return `data:image/png;base64,${image.toString('base64')}`;
}

export async function deleteTowerReward(guildId: string, rewardId: string): Promise<RpgTowerReward> {
  const existing = await prisma.rpgTowerReward.findUnique({ where: { id: rewardId } });
  if (!existing || (existing.guildId !== guildId && !(await prisma.rpgTowerReward.findFirst({ where: { id: rewardId, guildId }, select: { id: true } })))) throw new TowerError('Récompense introuvable.', 404);
  return prisma.rpgTowerReward.delete({ where: { id: rewardId } });
}

/**
 * Ouvre une nouvelle saison : le classement repart de zéro. Les éclats, les améliorations et
 * le record de tous les temps sont conservés, et les parties en cours continuent sans compter
 * pour la nouvelle saison. Avec `resetMilestones`, les paliers se regagnent : les articles
 * uniques déjà achetés, eux, restent acquis.
 */
export async function startTowerSeason(guildId: string, options: { resetMilestones?: boolean } = {}): Promise<number> {
  const now = new Date();
  await prisma.rpgTowerConfig.upsert({
    where: { guildId },
    update: { seasonStartedAt: now },
    create: { guildId, seasonStartedAt: now },
  });
  const reset = await prisma.rpgTowerProfile.updateMany({ where: { guildId }, data: { bestFloor: 0, bestRooms: 0, bestFloorAt: null } });

  if (options.resetMilestones !== false) {
    const milestones = await prisma.rpgTowerReward.findMany({ where: { guildId, kind: 'MILESTONE' }, select: { id: true } });
    const ids = milestones.map((reward) => reward.id);
    if (ids.length > 0) {
      await prisma.$executeRaw`
        UPDATE "rpg_tower_profiles"
        SET "claimedRewardIds" = ARRAY(SELECT id FROM unnest("claimedRewardIds") AS id WHERE NOT (id = ANY(${ids}::text[])))
        WHERE "guildId" = ${guildId} AND "claimedRewardIds" && ${ids}::text[]`;
    }
  }
  return reset.count;
}

/**
 * Remet la Tour à zéro. Toujours : parties en cours et terminées, éclats, améliorations,
 * records et paliers obtenus de tous les joueurs. Avec `everything`, aussi les réglages, les
 * étages dessinés et les récompenses. Ce qui a déjà été versé au profil RPG (pièces, XP,
 * objets, titres, rôles) n'est pas repris.
 */
export async function resetTower(guildId: string, options: { everything?: boolean } = {}) {
  return prisma.$transaction(async (tx) => {
    const runs = await tx.rpgTowerRun.deleteMany({ where: { guildId } });
    const profiles = await tx.rpgTowerProfile.deleteMany({ where: { guildId } });
    let rewards = 0;
    if (options.everything) {
      rewards = (await tx.rpgTowerReward.deleteMany({ where: { guildId } })).count;
      await tx.rpgTowerConfig.deleteMany({ where: { guildId } });
    }
    return { runs: runs.count, profiles: profiles.count, rewards };
  });
}

/** Fiche Tour d'un joueur, pour les administrateurs. Lecture seule : une partie expirée n'est pas soldée ici. */
export async function getTowerPlayerSummary(guildId: string, userId: string) {
  const [settings, profile, run] = await Promise.all([
    getTowerConfig(guildId),
    prisma.rpgTowerProfile.findUnique({ where: { guildId_userId: { guildId, userId } } }),
    prisma.rpgTowerRun.findFirst({ where: { guildId, userId, status: 'ACTIVE' }, orderBy: { startedAt: 'desc' } }),
  ]);
  const state = run ? parseState(run.state) : null;
  return {
    profile: profile
      ? {
        shards: profile.shards,
        lifetimeShards: profile.lifetimeShards,
        bestFloor: profile.bestFloor,
        bestFloorAllTime: profile.bestFloorAllTime,
        totalRuns: profile.totalRuns,
        weekShards: profile.weekShards,
        upgrades: parseTowerUpgrades(profile.upgrades, settings.upgrades),
        claimedRewardIds: profile.claimedRewardIds,
      }
      : null,
    activeRun: run && state
      ? {
        floor: run.floor,
        phase: state.phase,
        hp: state.hp,
        gold: state.gold,
        potions: state.potions,
        shardsAtStake: state.shards,
        floorsCleared: state.floorsCleared,
        lastActionAt: run.lastActionAt,
      }
      : null,
  };
}

/** Ajoute ou retire des éclats à un joueur. Le solde ne descend jamais sous zéro. */
export async function adjustTowerShards(guildId: string, userId: string, delta: number): Promise<number> {
  if (!Number.isInteger(delta) || delta === 0) throw new TowerError('Le montant doit être un entier non nul.', 400);
  const profile = await getOrCreateTowerProfile(guildId, userId);
  return prisma.$transaction(async (tx) => {
    await tx.$queryRaw`SELECT 1 FROM "rpg_tower_profiles" WHERE "id" = ${profile.id} FOR UPDATE`;
    const fresh = await tx.rpgTowerProfile.findUniqueOrThrow({ where: { id: profile.id } });
    const shards = Math.max(0, fresh.shards + delta);
    await tx.rpgTowerProfile.update({ where: { id: profile.id }, data: { shards } });
    return shards;
  });
}
