/**
 * Lecture des paris en points de clan pour les outils MCP et les tournois, et ce qu'ils
 * demandent au bot Rust, qui tient les paris (`rework-rust/src/discord/progression/clans`).
 */
import type { ClanBet, ClanBetParticipant, ClanBetSide } from '@prisma/client';
import { CLAN_BET_SETTINGS_SELECT, computeBetPot, engagedAmount, normalizeClanBetSettings } from '@kotbo/shared';
import prisma from '../../utils/db.js';
import { askRustBot } from '../core/askRustBot.js';
import { isModuleEnabled } from '../core/moduleGate.js';

type SideWithParticipants = ClanBetSide & { participants: ClanBetParticipant[] };
/** Un pari ne se lit jamais seul : son argent vit sur ses participants. */
export type FullBet = ClanBet & { sides: SideWithParticipants[] };

/** États dans lesquels un pari retient encore les mises. */
const OPEN_STATUSES = ['PENDING', 'LOCKED', 'ACTIVE'];

/** Chaque mouvement de points et le message du pari passent par la base et par Discord. */
const LONGEST_ANSWER_MS = 20_000;

/** Participants ayant réellement engagé une mise. Les invités n'ont rien payé. */
const joinedOf = (side: SideWithParticipants) => side.participants.filter((entry) => entry.status === 'JOINED');

export async function loadFullBet(betId: string): Promise<FullBet | null> {
  return prisma.clanBet.findUnique({
    where: { id: betId },
    include: { sides: { orderBy: { position: 'asc' }, include: { participants: { orderBy: { joinedAt: 'asc' } } } } },
  });
}

/** Enjeu total d'un pari. */
export function betPotOf(bet: FullBet): number {
  return computeBetPot(bet.sides.flatMap(joinedOf));
}

/** Camps d'un pari, tels qu'un arbitre extérieur doit les voir pour trancher. */
export function describeBetSides(bet: FullBet): Array<{
  position: number;
  label: string;
  capacity: number | null;
  engaged: number;
  members: Array<{ userId: string; engaged: number; onCredit: number }>;
}> {
  return bet.sides.map((side) => ({
    position: side.position,
    label: side.label,
    capacity: side.capacity,
    engaged: computeBetPot(joinedOf(side)),
    members: joinedOf(side).map((entry) => ({
      userId: entry.userId,
      engaged: engagedAmount(entry),
      onCredit: Math.max(0, entry.debt),
    })),
  }));
}

/**
 * Crédit encore engagé dans des paris non tranchés, par membre.
 *
 * Cette part de la dette n'est pas perdue : elle s'efface si le pari est
 * annulé, expire, ou tombe à la clôture d'une saison. La séparer du reste
 * évite de lire comme une somme due un total qui va fondre de lui-même.
 *
 * La clé est `userKey`, comme la dette elle-même : un membre à comptes liés
 * n'en a qu'une.
 */
export async function getEngagedBetCredit(guildId: string, userKeys?: string[]): Promise<Map<string, number>> {
  if (userKeys && userKeys.length === 0) return new Map();

  const rows = await prisma.clanBetParticipant.groupBy({
    by: ['userKey'],
    where: {
      status: 'JOINED',
      debt: { gt: 0 },
      ...(userKeys ? { userKey: { in: userKeys } } : {}),
      bet: { guildId, status: { in: OPEN_STATUSES } },
    },
    _sum: { debt: true },
  });

  return new Map(rows.map((row) => [row.userKey, row._sum.debt ?? 0]));
}

/** Les paris tournent : interrupteur ouvert, module de clans actif et au moins un clan. */
export async function areBetsAvailable(guildId: string): Promise<boolean> {
  const row = await prisma.guild.findUnique({ where: { id: guildId }, select: CLAN_BET_SETTINGS_SELECT });
  if (!normalizeClanBetSettings(row).betsEnabled || !(await isModuleEnabled(guildId, 'clans'))) return false;
  return (await prisma.clan.count({ where: { guildId } })) > 0;
}

async function ask(name: string, guildId: string, body: Record<string, unknown>): Promise<Record<string, unknown>> {
  const asked = await askRustBot('clans', name, guildId, body, LONGEST_ANSWER_MS);
  if (asked.state === 'unanswered') throw new Error(asked.reason);
  return (asked.answer ?? {}) as Record<string, unknown>;
}

export type OutcomeBetRefusal = 'disabled' | 'sides' | 'no-channel' | 'publish-failed';

/** Ouvre un pari libre sur l'issue d'un match : un camp par issue, à la mise minimale du serveur. */
export async function openOutcomeBet(params: {
  guildId: string;
  /** Salon de repli quand aucun salon de paris n'est réglé. */
  channelId: string | null;
  openedBy: string;
  subject: string;
  sides: string[];
}): Promise<{ ok: true; betId: string; channelId: string } | { ok: false; reason: OutcomeBetRefusal }> {
  const { guildId, ...body } = params;
  const answer = await ask('clan_predictions_open', guildId, body);
  if (answer.refused) return { ok: false, reason: answer.refused as OutcomeBetRefusal };
  return { ok: true, betId: String(answer.betId), channelId: String(answer.channelId) };
}

/** Tranche un pari ouvert par `openOutcomeBet` ; sans opposition ni gagnant, les mises sont rendues. */
export async function settleOutcomeBet(guildId: string, betId: string, side: number): Promise<void> {
  await ask('clan_predictions_settle', guildId, { betId, side });
}

type Settlement = { ok: true } | { ok: false; message: string };

const settlement = (answer: Record<string, unknown>): Settlement =>
  answer.refused ? { ok: false, message: String(answer.refused) } : { ok: true };

/** Désigne le camp gagnant par sa position ou son libellé. */
export async function settleBetBySide(guildId: string, betId: string, side: number | string): Promise<Settlement> {
  return settlement(await ask('clan_bet_settle', guildId, { betId, side }));
}

/** Annule le pari et rend les mises. */
export async function voidBetById(guildId: string, betId: string): Promise<Settlement> {
  return settlement(await ask('clan_bet_void', guildId, { betId }));
}
