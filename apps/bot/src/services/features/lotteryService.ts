/**
 * Loteries organisées par le staff.
 *
 * Le dashboard crée la loterie en brouillon, puis la publie : le bot pose alors dans le
 * salon un message avec un bouton par offre de tickets. À l'échéance, le cycle tire les
 * gagnants (un ticket = une chance, un lot par gagnant), remet les lots et publie les
 * résultats. Une annulation rembourse chaque achat.
 *
 * Les règles (validation, plafond, tirage) vivent dans `@kotbo/shared` ; ce service les
 * applique, écrit en base et parle à Discord.
 */
import { randomInt } from 'node:crypto';
import { AttachmentBuilder, type Client } from 'discord.js';
import { type LotteryPublishBlocker } from '@kotbo/shared';
import prisma from '../../utils/db.js';
import { resolveGuildLocale, type BotLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';
import { fetchGuildChannel } from '../../utils/panelMessage.js';
import { renderLotteryWheel, type WheelPerson } from './lotteryWheel.js';

/** Valeur dans [0, 1) tirée par le générateur cryptographique : un tirage ne se devine pas. */
function secureRandom(): number {
  return randomInt(0, 2 ** 32) / 2 ** 32;
}

export type PublishLotteryResult = { ok: true } | { ok: false; reason: LotteryPublishBlocker | 'NOT_DRAFT' | 'CHANNEL_UNAVAILABLE' };

/** Nom et avatar d'un membre pour la roue ; parti du serveur, son compte suffit. */
async function wheelPerson(client: Client, guildId: string, userId: string): Promise<WheelPerson> {
  const member = await client.guilds.cache.get(guildId)?.members.fetch(userId).catch(() => null);
  const user = member?.user ?? await client.users.fetch(userId).catch(() => null);
  return {
    name: member?.displayName ?? user?.displayName ?? userId,
    avatarUrl: (member ?? user)?.displayAvatarURL({ extension: 'png', size: 64 }) ?? null,
  };
}

/** GIF de la roue arrêtée sur le premier gagnant, ou `null` : l'annonce part alors sans lui. */
async function wheelAttachment(client: Client, lottery: { id: string; guildId: string }, winnerId: string, locale: BotLocale): Promise<AttachmentBuilder | null> {
  const entries = await prisma.lotteryEntry.findMany({
    where: { lotteryId: lottery.id, tickets: { gt: 0 } },
    select: { userId: true, tickets: true },
  });
  const gif = await renderLotteryWheel({
    entries,
    winnerId,
    people: async (userIds) => new Map(await Promise.all(userIds.map(async (userId) => [userId, await wheelPerson(client, lottery.guildId, userId)] as const))),
    othersLabel: (count) => m.lottery_wheel_others({ count }, { locale }),
    random: secureRandom,
  });
  return gif ? new AttachmentBuilder(gif, { name: 'lottery-wheel.gif' }) : null;
}

/** Pose la roue sur des résultats que le serveur Rust a déjà publiés : le texte, lui, ne change pas. */
export async function addWheelToResults(client: Client, guildId: string, lotteryId: string, channelId: string, messageId: string): Promise<void> {
  const lottery = await prisma.lottery.findUnique({ where: { id: lotteryId } });
  if (!lottery?.wheelAnimation || lottery.guildId !== guildId) return;
  const winner = await prisma.lotteryWinner.findFirst({ where: { lotteryId }, orderBy: { rank: 'asc' } });
  if (!winner) return;
  const wheel = await wheelAttachment(client, lottery, winner.userId, await resolveGuildLocale(lottery.guildId));
  const channel = wheel ? await fetchGuildChannel(client, lottery.guildId, channelId) : null;
  if (!wheel || !channel?.isTextBased()) return;
  await channel.messages.edit(messageId, { files: [wheel] });
}

export type LotteryRerollResult = 'rerolled' | 'not_pending' | 'no_candidate';
