/**
 * Donjons : édition depuis le dashboard, et parties des joueurs.
 *
 * Une partie vit en base et non dans un collecteur de boutons, pour survivre à un
 * redémarrage du bot. Elle se joue pourtant d'une traite : quitter le donjon la clôt, et
 * une trop longue inactivité compte comme une défaite (`DUNGEON_IDLE_TIMEOUT_MINUTES`).
 * Chaque écriture d'une partie est conditionnée à l'étage attendu : deux clics sur le même
 * bouton ne jouent qu'un combat, et un vieux message ne peut pas rejouer un étage franchi.
 */

import { type Client } from 'discord.js';
import type { Prisma, RpgDungeon, RpgDungeonRun } from '@prisma/client';
import prisma from '../../../utils/db.js';
import { resolveGuildLocale } from '../../../utils/i18n.js';
import * as m from '../../../lib/paraglide/messages.js';
import { checkLevelUp, getOrCreateRpgProfile, getRpgRules } from '../economyService.js';
import { seedDefaultMonsters } from '../combatService.js';
import { listGuildMonsters, type ResolvedMonster } from './rpgBestiaryService.js';
import { addInventoryQuantity, lockRpgProfile } from './rpgInventoryWrites.js';
import { assertFirstKillRole, type FirstKillResult } from './rpgFirstKillService.js';
import { assertGuildTitle } from './rpgTitleService.js';
import {
  dungeonPayout,
  groupDungeonLoot,
  isDungeonRunExpired,
  normalizeDungeonInput,
  parseDungeonLoot,
  type DungeonInput,
  type DungeonLoot,
} from './rpgDungeonPolicy.js';
import { UserFacingError } from '../../../utils/userFacingError.js';

class DungeonError extends UserFacingError {
  constructor(message: string, readonly status: number) {
    super(message);
    this.name = 'DungeonError';
  }
}

export type DungeonRefusal =
  | { kind: 'not_found' }
  | { kind: 'disabled' }
  | { kind: 'broken' }
  | { kind: 'level'; level: number }
  | { kind: 'cooldown'; readyAt: Date }
  | { kind: 'energy'; energy: number; cost: number }
  | { kind: 'health' }
  | { kind: 'active_run' }
  | { kind: 'expired'; minutes: number }
  | { kind: 'stale' };

/** Refus d'une action de joueur, traduit par le panneau dans la langue du joueur. */
export class DungeonRefused extends UserFacingError {
  constructor(readonly refusal: DungeonRefusal) {
    super(`Donjon refusé : ${refusal.kind}`);
    this.name = 'DungeonRefused';
  }
}

export type DungeonFloor = { bossName: string; boss: ResolvedMonster | null };

/**
 * Boss du bestiaire effectif, désactivés compris : un boss retiré de la salle des boss reste
 * jouable en donjon, ce qui permet d'en réserver à un donjon.
 */
async function loadGuildBosses(guildId: string): Promise<Map<string, ResolvedMonster>> {
  await seedDefaultMonsters();
  const bosses = await listGuildMonsters(guildId, { isBoss: true, includeDisabled: true });
  return new Map(bosses.map((boss) => [boss.name, boss]));
}

function floorsOf(source: { bossNames: string[] }, bosses: Map<string, ResolvedMonster>): DungeonFloor[] {
  return source.bossNames.map((bossName) => ({ bossName, boss: bosses.get(bossName) ?? null }));
}

// ─────────────────────────────────────────────────────────────
// Dashboard
// ─────────────────────────────────────────────────────────────

const DUNGEON_TITLES_INCLUDE = {
  completionTitle: { select: { name: true } },
  firstClearTitle: { select: { name: true } },
} as const satisfies Prisma.RpgDungeonInclude;

export async function listDungeonBossChoices(guildId: string) {
  const bosses = await loadGuildBosses(guildId);
  return [...bosses.values()].map((boss) => ({
    name: boss.name,
    emoji: boss.emoji,
    level: boss.level,
    health: boss.health,
    attack: boss.attack,
    defense: boss.defense,
    speed: boss.speed,
    xpReward: boss.xpReward,
    coinReward: boss.coinReward,
    enabled: boss.enabled,
  }));
}

export async function listGuildDungeons(guildId: string) {
  const [dungeons, bosses, runs] = await Promise.all([
    prisma.rpgDungeon.findMany({
      where: { guildId },
      orderBy: [{ levelRequired: 'asc' }, { name: 'asc' }],
      include: DUNGEON_TITLES_INCLUDE,
    }),
    loadGuildBosses(guildId),
    prisma.rpgDungeonRun.groupBy({ by: ['dungeonId', 'status'], where: { guildId }, _count: { _all: true } }),
  ]);

  const countOf = (dungeonId: string, status?: string) => runs
    .filter((row) => row.dungeonId === dungeonId && (status === undefined || row.status === status))
    .reduce((sum, row) => sum + row._count._all, 0);

  return dungeons.map((dungeon) => ({
    ...dungeon,
    floors: floorsOf(dungeon, bosses).map(({ bossName, boss }) => ({
      bossName,
      found: boss !== null,
      emoji: boss?.emoji ?? null,
      level: boss?.level ?? null,
      bossEnabled: boss?.enabled ?? null,
    })),
    runs: countOf(dungeon.id),
    completions: countOf(dungeon.id, 'COMPLETED'),
    defeats: countOf(dungeon.id, 'DEFEATED'),
  }));
}

async function findGuildItem(client: Prisma.TransactionClient, guildId: string, name: string) {
  // L'objet du serveur l'emporte sur le livré du même nom, comme pour les butins.
  const items = await client.rpgItem.findMany({
    where: { name, OR: [{ guildId: null }, { guildId }] },
    select: { id: true, emoji: true, guildId: true },
  });
  return items.find((candidate) => candidate.guildId !== null) ?? items[0] ?? null;
}

async function findOwnedDungeon(guildId: string, dungeonId: string): Promise<RpgDungeon> {
  const dungeon = await prisma.rpgDungeon.findUnique({ where: { id: dungeonId } });
  if (!dungeon) throw new DungeonError(m.x5_dungeon_not_found({}, { locale: await resolveGuildLocale(guildId) }), 404);
  if ((dungeon.guildId !== guildId && !(await prisma.rpgDungeon.findFirst({ where: { id: dungeonId, guildId }, select: { id: true } })))) throw new DungeonError(m.x5_dungeon_other_guild({}, { locale: await resolveGuildLocale(guildId) }), 403);
  return dungeon;
}

export async function saveGuildDungeon(
  client: Client,
  guildId: string,
  input: DungeonInput,
  dungeonId?: string,
): Promise<{ dungeon: RpgDungeon; created: boolean }> {
  const locale = await resolveGuildLocale(guildId);
  const normalized = normalizeDungeonInput(input, locale);
  if (!normalized.ok) throw new DungeonError(normalized.error, 400);
  const data = normalized.value;

  const bosses = await loadGuildBosses(guildId);
  const unknown = data.bossNames.find((bossName) => !bosses.has(bossName));
  if (unknown) throw new DungeonError(m.x5_dungeon_unknown_boss({ name: unknown }, { locale }), 400);

  for (const itemName of [data.completionItemName, data.firstClearItemName]) {
    if (itemName && !(await findGuildItem(prisma, guildId, itemName))) {
      throw new DungeonError(m.x5_dungeon_unknown_item({ name: itemName }, { locale }), 400);
    }
  }
  for (const titleId of [data.completionTitleId, data.firstClearTitleId]) {
    await assertGuildTitle(guildId, titleId).catch((err: Error) => {
      throw new DungeonError(err.message, 400);
    });
  }
  for (const roleId of [data.completionRoleId, data.firstClearRoleId]) {
    await assertFirstKillRole(client, guildId, roleId).catch((err: Error) => {
      throw new DungeonError(err.message, 400);
    });
  }

  const twin = await prisma.rpgDungeon.findUnique({ where: { guildId_name: { guildId, name: data.name } }, select: { id: true } });
  if (twin && twin.id !== dungeonId) throw new DungeonError(m.x5_dungeon_name_taken({ name: data.name }, { locale }), 409);

  if (!dungeonId) {
    const [count, { dungeonsPerGuildMax }] = await Promise.all([prisma.rpgDungeon.count({ where: { guildId } }), getRpgRules(guildId)]);
    if (count >= dungeonsPerGuildMax) {
      throw new DungeonError(m.x5_dungeon_max_per_guild({ max: dungeonsPerGuildMax }, { locale }), 400);
    }
    return { dungeon: await prisma.rpgDungeon.create({ data: { guildId, ...data } }), created: true };
  }

  await findOwnedDungeon(guildId, dungeonId);
  return { dungeon: await prisma.rpgDungeon.update({ where: { id: dungeonId }, data }), created: false };
}

export async function setGuildDungeonEnabled(guildId: string, dungeonId: string, enabled: boolean): Promise<RpgDungeon> {
  await findOwnedDungeon(guildId, dungeonId);
  return prisma.rpgDungeon.update({ where: { id: dungeonId }, data: { enabled } });
}

/**
 * Efface le premier vainqueur : le prochain joueur à terminer le donjon touche la prime.
 * Ce que l'ancien vainqueur a reçu lui reste acquis.
 */
export async function clearDungeonFirstClear(guildId: string, dungeonId: string): Promise<RpgDungeon> {
  await findOwnedDungeon(guildId, dungeonId);
  return prisma.rpgDungeon.update({ where: { id: dungeonId }, data: { firstClearUserId: null, firstClearAt: null } });
}

/**
 * Supprime un donjon. Les parties en cours sont d'abord soldées comme une sortie volontaire :
 * la cascade les effacerait, et avec elles le butin que les joueurs avaient déjà gagné. Une
 * partie déjà expirée reste perdue, comme partout ailleurs.
 */
export async function deleteGuildDungeon(guildId: string, dungeonId: string): Promise<{ dungeon: RpgDungeon; settledRuns: number }> {
  const dungeon = await findOwnedDungeon(guildId, dungeonId);
  const active = await prisma.rpgDungeonRun.findMany({ where: { dungeonId, status: 'ACTIVE' }, select: { id: true, userId: true } });

  let settledRuns = 0;
  for (const run of active) {
    const settled = await leaveDungeon(guildId, run.userId, run.id).catch(() => null);
    if (settled) settledRuns += 1;
  }

  await prisma.rpgDungeon.delete({ where: { id: dungeonId } });
  return { dungeon, settledRuns };
}

// ─────────────────────────────────────────────────────────────
// Parties
// ─────────────────────────────────────────────────────────────

export type DungeonRunState = {
  run: RpgDungeonRun;
  dungeon: RpgDungeon;
  /** Étages de la partie, figés à l'entrée. */
  floors: DungeonFloor[];
  loot: DungeonLoot[];
  /** Vrai quand la partie a dépassé le délai d'inactivité : elle ne se joue plus. */
  expired: boolean;
};

export async function getActiveDungeonRun(guildId: string, userId: string): Promise<DungeonRunState | null> {
  const run = await prisma.rpgDungeonRun.findFirst({
    where: { guildId, userId, status: 'ACTIVE' },
    include: { dungeon: true },
    orderBy: { startedAt: 'desc' },
  });
  if (!run) return null;

  const { dungeon, ...rest } = run;
  const [bosses, { dungeonIdleTimeoutMin }] = await Promise.all([loadGuildBosses(guildId), getRpgRules(guildId)]);
  return {
    run: rest,
    dungeon,
    floors: floorsOf(run, bosses),
    loot: parseDungeonLoot(run.loot),
    expired: isDungeonRunExpired(run.lastActionAt, Date.now(), dungeonIdleTimeoutMin),
  };
}

/** Clôt une partie restée inactive trop longtemps, sans rien verser. */
async function expireDungeonRun(tx: Prisma.TransactionClient, runId: string): Promise<void> {
  await tx.rpgDungeonRun.updateMany({
    where: { id: runId, status: 'ACTIVE' },
    data: { status: 'DEFEATED', endedAt: new Date() },
  });
}

export type DungeonSettlement = {
  outcome: 'COMPLETED' | 'LEFT' | 'DEFEATED';
  dungeon: RpgDungeon;
  floorsCleared: number;
  totalFloors: number;
  coins: number;
  xp: number;
  /** `granted` est faux pour un objet retiré du catalogue depuis qu'il est tombé. */
  items: Array<DungeonLoot & { quantity: number; granted: boolean }>;
  /** Titre du coffre, s'il vient d'être obtenu. */
  chestTitleName: string | null;
  /** Rôle du coffre, s'il a bien été attribué. */
  chestRoleId: string | null;
  /** Prime du premier vainqueur, si ce joueur est le premier du serveur à terminer. */
  firstClear: FirstKillResult | null;
  levelUp: number | null;
};

type DungeonClearExtras = Pick<DungeonSettlement, 'chestTitleName' | 'chestRoleId' | 'firstClear'>;

const NO_CLEAR_EXTRAS: DungeonClearExtras = { chestTitleName: null, chestRoleId: null, firstClear: null };

/** Verse ce que la sortie rapporte. À appeler dans la transaction qui clôt la partie. */
async function payDungeonRun(
  tx: Prisma.TransactionClient,
  guildId: string,
  profileId: string,
  run: { xpEarned: number; coinsEarned: number; loot: unknown },
  dungeon: RpgDungeon,
  outcome: 'COMPLETED' | 'LEFT' | 'DEFEATED',
): Promise<Pick<DungeonSettlement, 'coins' | 'xp' | 'items'>> {
  const payout = dungeonPayout({ ...run, loot: parseDungeonLoot(run.loot) }, outcome, dungeon);

  if (payout.coins > 0 || payout.xp > 0) {
    await tx.rpgProfile.update({
      where: { id: profileId },
      data: { balance: { increment: payout.coins }, xp: { increment: payout.xp } },
    });
  }

  const items: DungeonSettlement['items'] = [];
  for (const entry of groupDungeonLoot(payout.items)) {
    const item = await findGuildItem(tx, guildId, entry.itemName);
    if (item) await addInventoryQuantity(tx, profileId, item.id, entry.quantity);
    items.push({ ...entry, emoji: entry.emoji ?? item?.emoji ?? null, granted: item !== null });
  }

  return { coins: payout.coins, xp: payout.xp, items };
}

async function levelUpAfter(guildId: string, userId: string, levelBefore: number): Promise<number | null> {
  await checkLevelUp(guildId, userId);
  const after = await prisma.rpgProfile.findUnique({ where: { guildId_userId: { guildId, userId } }, select: { level: true } });
  return after && after.level > levelBefore ? after.level : null;
}

/**
 * Sortie avec le butin. C'est aussi ce qui arrive à une partie quand le joueur quitte le
 * donjon par un autre chemin que ce bouton : elle ne se reprend pas.
 */
export async function leaveDungeon(guildId: string, userId: string, runId: string): Promise<DungeonSettlement> {
  const profile = await getOrCreateRpgProfile(guildId, userId);
  const { dungeonIdleTimeoutMin } = await getRpgRules(guildId);

  const settled = await prisma.$transaction(async (tx) => {
    await lockRpgProfile(tx, profile.id);
    const run = await tx.rpgDungeonRun.findUnique({ where: { id: runId }, include: { dungeon: true } });
    if (!run || run.guildId !== guildId || run.userId !== userId) throw new DungeonRefused({ kind: 'not_found' });
    if (run.status === 'ACTIVE' && isDungeonRunExpired(run.lastActionAt, Date.now(), dungeonIdleTimeoutMin)) {
      await expireDungeonRun(tx, run.id);
      return null;
    }

    const claimed = await tx.rpgDungeonRun.updateMany({
      where: { id: runId, status: 'ACTIVE' },
      data: { status: 'LEFT', endedAt: new Date() },
    });
    if (claimed.count === 0) throw new DungeonRefused({ kind: 'stale' });

    const paid = await payDungeonRun(tx, guildId, profile.id, run, run.dungeon, 'LEFT');
    return { ...paid, dungeon: run.dungeon, floorsCleared: run.floorsCleared, totalFloors: run.bossNames.length };
  });
  // Levé hors de la transaction : à l'intérieur, il annulerait la clôture de la partie expirée.
  if (!settled) throw new DungeonRefused({ kind: 'expired', minutes: dungeonIdleTimeoutMin });

  const levelUp = settled.xp > 0 ? await levelUpAfter(guildId, userId, profile.level) : null;
  return { outcome: 'LEFT', ...settled, ...NO_CLEAR_EXTRAS, levelUp };
}
