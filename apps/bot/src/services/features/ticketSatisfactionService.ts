import prisma, { prismaRead } from '../../utils/db.js';
import { logger } from '../../utils/logger.js';
import {
  ActionRowBuilder,
  ButtonBuilder,
  ButtonStyle,
  EmbedBuilder,
  type Client,
} from 'discord.js';
import { COLORS } from '../../utils/embeds.js';
import * as m from '../../lib/paraglide/messages.js';
import { resolveGuildLocale } from '../../utils/i18n.js';
import { notifyMany } from '../notifications/notifyService.js';

/** Bornes du délai d'expiration du bouton « Ajouter un commentaire », en secondes. */
const COMMENT_TIMEOUT_MIN = 30;
const COMMENT_TIMEOUT_MAX = 900;
export const DEFAULT_COMMENT_TIMEOUT = 120;

export function clampCommentTimeout(seconds: unknown): number {
  const value = Math.round(Number(seconds));
  if (!Number.isFinite(value)) return DEFAULT_COMMENT_TIMEOUT;
  return Math.min(Math.max(value, COMMENT_TIMEOUT_MIN), COMMENT_TIMEOUT_MAX);
}

export async function sendSatisfactionSurvey(client: Client, guildId: string, ticketId: string, userId: string, _staffId?: string): Promise<void> {
  try {
    const user = await client.users.fetch(userId).catch(() => null);
    if (!user) return;

    const existing = await prismaRead.ticketSatisfaction.findUnique({
      where: { guildId_ticketId_userId: { guildId, ticketId, userId } },
    });
    if (existing) return;

    const locale = await resolveGuildLocale(guildId);
    const embed = new EmbedBuilder()
      .setColor(COLORS.primary)
      .setTitle(m.y6_tsat_survey_title({}, { locale }))
      .setDescription(m.y6_tsat_survey_desc({}, { locale }))
      .setFooter({ text: m.y6_tsat_survey_footer({ id: ticketId.slice(-6) }, { locale }) })
      .setTimestamp();

    const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
      new ButtonBuilder().setCustomId(`satisfaction:${guildId}:${ticketId}:1`).setEmoji('😡').setLabel('1').setStyle(ButtonStyle.Danger),
      new ButtonBuilder().setCustomId(`satisfaction:${guildId}:${ticketId}:2`).setEmoji('😕').setLabel('2').setStyle(ButtonStyle.Danger),
      new ButtonBuilder().setCustomId(`satisfaction:${guildId}:${ticketId}:3`).setEmoji('😐').setLabel('3').setStyle(ButtonStyle.Secondary),
      new ButtonBuilder().setCustomId(`satisfaction:${guildId}:${ticketId}:4`).setEmoji('🙂').setLabel('4').setStyle(ButtonStyle.Success),
      new ButtonBuilder().setCustomId(`satisfaction:${guildId}:${ticketId}:5`).setEmoji('🤩').setLabel('5').setStyle(ButtonStyle.Success),
    );

    await user.send({ embeds: [embed], components: [row], allowedMentions: { parse: [] } }).catch(() => {
      logger.debug('TicketSatisfaction', `Impossible d'envoyer le sondage à ${userId} (DM fermés)`);
    });
  } catch (error) {
    logger.error('TicketSatisfaction', 'Erreur envoi sondage:', error);
  }
}

const DAY_MS = 86_400_000;

type DailyRow = { rating: number; createdAt: Date; hasComment: boolean };
type DayBucket = { date: string; count: number; average: number | null; comments: number };
type PeriodSummary = { count: number; average: number | null; comments: number };

/**
 * Découpe les notes en jours UTC sur la période demandée et sur celle d'avant,
 * de même longueur, pour que les deux courbes se superposent point à point.
 */
export function bucketSatisfactionDaily(rows: DailyRow[], days: number, now: Date = new Date()) {
  const today = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate());
  const currentStart = today - (days - 1) * DAY_MS;
  const previousStart = currentStart - days * DAY_MS;
  const fresh = (start: number) =>
    Array.from({ length: days }, (_, i) => ({ date: new Date(start + i * DAY_MS).toISOString().slice(0, 10), count: 0, sum: 0, comments: 0 }));
  const current = fresh(currentStart);
  const previous = fresh(previousStart);

  for (const row of rows) {
    const at = row.createdAt.getTime();
    const bucket = at >= currentStart ? current[Math.floor((at - currentStart) / DAY_MS)] : at >= previousStart ? previous[Math.floor((at - previousStart) / DAY_MS)] : null;
    if (!bucket) continue;
    bucket.count += 1;
    bucket.sum += row.rating;
    if (row.hasComment) bucket.comments += 1;
  }

  const finish = (list: typeof current): { daily: DayBucket[]; summary: PeriodSummary } => {
    const count = list.reduce((n, d) => n + d.count, 0);
    const sum = list.reduce((n, d) => n + d.sum, 0);
    return {
      daily: list.map((d) => ({ date: d.date, count: d.count, average: d.count ? d.sum / d.count : null, comments: d.comments })),
      summary: { count, average: count ? sum / count : null, comments: list.reduce((n, d) => n + d.comments, 0) },
    };
  };
  const cur = finish(current);
  const prev = finish(previous);
  return { days, current: cur.daily, previous: prev.daily, summary: { current: cur.summary, previous: prev.summary } };
}

/** Évolution des notes sur `days` jours et sur la période d'avant — alimente la courbe de l'onglet Satisfaction. */
export async function getSatisfactionTrend(guildId: string, days: number) {
  const span = Math.min(Math.max(Math.trunc(days) || 30, 7), 365);
  const since = new Date(Date.now() - (2 * span + 1) * DAY_MS);
  const rows = await prismaRead.ticketSatisfaction.findMany({
    where: { guildId, createdAt: { gte: since } },
    select: { rating: true, createdAt: true, comment: true },
    take: 50_000,
  });
  return bucketSatisfactionDaily(
    (rows as { rating: number; createdAt: Date; comment: string | null }[]).map((r) => ({ rating: r.rating, createdAt: r.createdAt, hasComment: r.comment !== null })),
    span,
  );
}

/** Supprime un avis et, si possible, son message dans le salon des avis. Faux si l'avis n'existe pas sur ce serveur. */
export async function deleteSatisfactionReview(client: Client, guildId: string, id: string): Promise<boolean> {
  const row = await prisma.ticketSatisfaction.findFirst({
    where: { id, guildId },
    select: { reviewLogChannelId: true, reviewLogMessageId: true },
  });
  if (!row) return false;
  if (row.reviewLogChannelId && row.reviewLogMessageId) {
    const channel = await client.channels.fetch(row.reviewLogChannelId).catch(() => null);
    if (channel?.isTextBased() && 'guildId' in channel && channel.guildId === guildId) {
      await channel.messages.delete(row.reviewLogMessageId).catch(() => null);
    }
  }
  await prisma.ticketSatisfaction.deleteMany({ where: { id, guildId } });
  return true;
}

/** Prévient le propriétaire et les managers qu'un membre du staff demande la suppression d'un avis. */
export async function requestSatisfactionReviewDeletion(client: Client, guildId: string, id: string, requesterId: string): Promise<boolean> {
  const row = await prisma.ticketSatisfaction.findFirst({ where: { id, guildId }, select: { rating: true, ticketId: true } });
  if (!row) return false;
  const [guild, managers] = await Promise.all([
    client.guilds.fetch(guildId).catch(() => null),
    prisma.staffMember.findMany({
      where: { guildId, grade: { in: ['Manager', 'Admin', 'Administrateur', 'Fondateur', 'Direction'] } },
      select: { userId: true },
    }).catch(() => []),
  ]);
  const recipients = new Set(managers.map((m) => m.userId));
  if (guild?.ownerId) recipients.add(guild.ownerId);
  recipients.delete(requesterId);
  await notifyMany(recipients, {
    guildId,
    kind: 'tickets.review_deletion_request',
    title: "Demande de suppression d'un avis",
    message: `<@${requesterId}> demande la suppression de l'avis ${row.rating}/5 du ticket #${row.ticketId.slice(-6)}.`,
    link: '/tickets',
    actorId: requesterId,
    dm: false,
  });
  return true;
}

/**
 * Retire du salon des avis les embeds publiés pour un membre, dans le cadre
 * d'une demande d'effacement RGPD. À appeler *avant* de supprimer les lignes en
 * base : l'identifiant du message n'est stocké que là, et une ligne effacée
 * rendrait l'embed impossible à retrouver.
 *
 * La référence n'est vidée que si le message a bien disparu : un échec (droits
 * retirés, salon indisponible) laisse la ligne intacte pour permettre un
 * nouvel essai plutôt que d'abandonner l'embed en place.
 */
export async function deleteSatisfactionReviewMessages(
  client: Client,
  userId: string,
  guildId?: string,
): Promise<{ deleted: number; cleared: number; failed: number }> {
  const rows = await prisma.ticketSatisfaction.findMany({
    where: {
      userId,
      ...(guildId ? { guildId } : {}),
      reviewLogMessageId: { not: null },
    },
    select: {
      guildId: true,
      ticketId: true,
      reviewLogChannelId: true,
      reviewLogMessageId: true,
    },
  });

  let deleted = 0;
  let cleared = 0;
  let failed = 0;

  for (const row of rows) {
    const channel = row.reviewLogChannelId
      ? await client.channels.fetch(row.reviewLogChannelId).catch(() => null)
      : null;

    // Trois issues distinctes : l'embed a été retiré, il avait déjà disparu, ou
    // il est toujours là. Les deux premières libèrent la référence, mais seule
    // la première est une suppression - les confondre faisait annoncer des
    // embeds retirés que personne n'avait touchés.
    let removed = false;
    let alreadyGone = false;

    if (!channel?.isTextBased()) {
      // Salon supprimé ou devenu inaccessible : l'embed n'est plus atteignable,
      // garder la référence n'apporterait rien.
      alreadyGone = true;
    } else {
      const message = await channel.messages.fetch(row.reviewLogMessageId!).catch(() => null);
      if (!message) {
        alreadyGone = true;
      } else {
        removed = await message.delete().then(() => true).catch(() => false);
      }
    }

    if (!removed && !alreadyGone) {
      failed += 1;
      continue;
    }

    if (removed) deleted += 1;
    else cleared += 1;

    await prisma.ticketSatisfaction.updateMany({
      where: { guildId: row.guildId, ticketId: row.ticketId, userId },
      data: { reviewLogChannelId: null, reviewLogMessageId: null },
    });
  }

  if (deleted > 0 || cleared > 0 || failed > 0) {
    logger.info(
      'TicketSatisfaction',
      `Effacement RGPD des avis de ${userId}: ${deleted} embed(s) retiré(s), ${cleared} déjà absent(s), ${failed} en échec`,
    );
  }
  return { deleted, cleared, failed };
}
