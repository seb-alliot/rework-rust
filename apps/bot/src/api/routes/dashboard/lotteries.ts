/**
 * Loteries du dashboard : création en brouillon, publication, tirage anticipé,
 * annulation avec remboursement, remise des lots libres, nouveau tirage d'un rang.
 *
 * Réservé aux administrateurs du dashboard : chaque écriture demande `canManageSettings`,
 * comme les statistiques et le bilan, qui montrent ce que chaque membre a joué.
 * Les règles de forme viennent de `@kotbo/shared`, celles qui touchent le serveur (salon,
 * objets, rôles que le bot peut donner) sont vérifiées ici.
 */
import { Hono, type Context } from 'hono';
import { createMiddleware } from 'hono/factory';
import type { Client } from 'discord.js';
import type { Prisma } from '@prisma/client';
import {
  lotteryErrorCode,
  readStoredLotteryOffers,
  readStoredLotteryPrizes,
  sameLotteryOfferTerms,
  validateLotteryAppearance,
  validateLotteryDetails,
  validateLotteryEndsAt,
  validateLotteryOffers,
  validateLotteryPrizes,
  validateLotteryText,
  type LotteryAppearanceError,
  type LotteryDetailsError,
  type LotteryOffer,
  type LotteryOfferError,
  type LotteryPrize,
  type LotteryPrizeError,
  type LotteryPublishBlocker,
} from '@kotbo/shared';
import prisma from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';
import { getGuildName, pushAudit, broadcastDashboardStateChange } from '../../shared.js';
import { botMember, roleBlockerOf } from '../../../utils/botRoleAccess.js';
import { isGuildChannel } from '../../../utils/panelMessage.js';
import {
  cancelLottery,
  decideLotteryRequest,
  drawLottery,
  publishLottery,
  queueLotteryEventSync,
  refreshLotteryMessage,
  rerollLotteryWinner,
  retryLotteryPrizes,
} from '../../../services/features/lotteryService.js';
import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';

type InputError = LotteryDetailsError | LotteryOfferError | LotteryPrizeError | LotteryAppearanceError;

function refuse(c: Context, status: number, code: string, message: string): Response {
  return send(c, { error: message, code }, status);
}

function refuseInput(c: Context, error: InputError): Response {
  return refuse(c, 400, lotteryErrorCode(error), `Loterie invalide (${error}).`);
}

const PUBLISH_REFUSALS: Record<LotteryPublishBlocker | 'NOT_DRAFT' | 'CHANNEL_UNAVAILABLE', string> = {
  NO_CHANNEL: 'Choisis un salon avant de publier.',
  NO_OFFER: 'Ajoute au moins une offre de tickets avant de publier.',
  NO_PRIZE: 'Ajoute au moins un lot avant de publier.',
  END_TOO_SOON: 'Le tirage est trop proche pour publier.',
  NOT_DRAFT: 'Cette loterie a déjà été publiée.',
  CHANNEL_UNAVAILABLE: 'Le bot ne peut pas écrire dans ce salon.',
};

interface LotteryBody {
  title?: unknown;
  description?: unknown;
  channelId?: unknown;
  endsAt?: unknown;
  maxTicketsPerMember?: unknown;
  maxTickets?: unknown;
  requestChannelId?: unknown;
  wheelAnimation?: unknown;
  requiredRoleIds?: unknown;
  offers?: unknown;
  prizes?: unknown;
  appearance?: unknown;
}

/** Objets cités par les offres et les lots qui n'existent pas sur ce serveur. */
async function unknownItemIds(guildId: string, offers: readonly LotteryOffer[], prizes: readonly LotteryPrize[]): Promise<string[]> {
  const ids = [...new Set([
    ...offers.flatMap((offer) => (offer.kind === 'ITEM' ? [offer.itemId] : [])),
    ...prizes.flatMap((prize) => (prize.kind === 'ITEM' ? [prize.itemId] : [])),
  ])];
  if (ids.length === 0) return [];
  const found = await prisma.rpgItem.findMany({
    where: { id: { in: ids }, OR: [{ guildId: null }, { guildId }] },
    select: { id: true },
  });
  const known = new Set(found.map((item) => item.id));
  return ids.filter((id) => !known.has(id));
}

/** Rôles de lot que le bot ne pourra pas donner : absents, gérés, ou au-dessus de lui. */
async function blockedRoleIds(client: Client, guildId: string, prizes: readonly LotteryPrize[]): Promise<string[]> {
  const roleIds = prizes.flatMap((prize) => (prize.kind === 'ROLE' ? [prize.roleId] : []));
  if (roleIds.length === 0) return [];
  const guild = client.guilds.cache.get(guildId);
  if (!guild) return roleIds;
  const me = await botMember(guild);
  return roleIds.filter((roleId) => roleBlockerOf(guild.roles.cache.get(roleId), me) !== null);
}

/**
 * Lit et vérifie le corps d'une création ou d'une modification de brouillon. Les champs
 * absents reprennent `current` : la page peut n'envoyer qu'une partie du formulaire.
 */
async function readDraftInput(
  c: Context,
  client: Client,
  guildId: string,
  body: LotteryBody,
  current: {
    title: string;
    description: string;
    channelId: string | null;
    endsAt: Date;
    maxTicketsPerMember: number;
    maxTickets: number | null;
    requestChannelId: string | null;
    wheelAnimation: boolean;
    requiredRoleIds: string[];
    offers: unknown;
    prizes: unknown;
    appearance: unknown;
  } | null,
) {
  const details = validateLotteryDetails({
    title: body.title ?? current?.title,
    description: body.description ?? current?.description,
    endsAt: body.endsAt ?? current?.endsAt,
    maxTicketsPerMember: body.maxTicketsPerMember ?? current?.maxTicketsPerMember,
    maxTickets: body.maxTickets === undefined ? current?.maxTickets : body.maxTickets,
    requiredRoleIds: body.requiredRoleIds ?? current?.requiredRoleIds,
  }, new Date());
  if ('error' in details) return { response: refuseInput(c, details.error) };

  const offers = validateLotteryOffers(body.offers ?? current?.offers ?? []);
  if ('error' in offers) return { response: refuseInput(c, offers.error) };
  const prizes = validateLotteryPrizes(body.prizes ?? current?.prizes ?? []);
  if ('error' in prizes) return { response: refuseInput(c, prizes.error) };
  const appearance = validateLotteryAppearance(body.appearance === undefined ? current?.appearance : body.appearance);
  if ('error' in appearance) return { response: refuseInput(c, appearance.error) };

  const channelId = readChannel(body.channelId, current?.channelId ?? null);
  const requestChannelId = readChannel(body.requestChannelId, current?.requestChannelId ?? null);
  if (!(await channelsExist(guildId, [channelId, requestChannelId]))) {
    return { response: refuse(c, 400, 'lot_bad_channel', 'Salon invalide.') };
  }
  if ((await unknownItemIds(guildId, offers.offers, prizes.prizes)).length > 0) {
    return { response: refuse(c, 400, 'lot_unknown_item', 'Un objet choisi n\'existe pas sur ce serveur.') };
  }
  if ((await blockedRoleIds(client, guildId, prizes.prizes)).length > 0) {
    return { response: refuse(c, 400, 'lot_bad_role', 'Le bot ne peut pas donner un des rôles choisis.') };
  }

  const wheelAnimation = readFlag(body.wheelAnimation, current?.wheelAnimation ?? true);
  return {
    input: { ...details.details, channelId, requestChannelId, wheelAnimation, offers: offers.offers, prizes: prizes.prizes, appearance: appearance.appearance },
  };
}

/** Case du formulaire : absente ou illisible = inchangée. */
function readFlag(value: unknown, current: boolean): boolean {
  return typeof value === 'boolean' ? value : current;
}

/** Salon reçu du formulaire : absent = inchangé, vide = aucun. */
function readChannel(value: unknown, current: string | null): string | null {
  if (value === undefined) return current;
  return typeof value === 'string' && value ? value : null;
}

/**
 * Apparence envoyée pour une loterie ouverte : les boutons des offres (sans toucher à ce
 * qu'elles vendent) et l'annonce. Seul ce qui est envoyé est rendu, pour être écrit.
 */
function readOpenLook(body: LotteryBody, storedOffers: unknown):
  | { data: { offers?: Prisma.InputJsonValue; appearance?: Prisma.InputJsonValue } }
  | { error: LotteryOfferError | LotteryAppearanceError | 'OFFERS_LOCKED' } {
  const data: { offers?: Prisma.InputJsonValue; appearance?: Prisma.InputJsonValue } = {};
  if (body.offers !== undefined) {
    const offers = validateLotteryOffers(body.offers);
    if ('error' in offers) return offers;
    if (!sameLotteryOfferTerms(readStoredLotteryOffers(storedOffers), offers.offers)) return { error: 'OFFERS_LOCKED' };
    data.offers = offers.offers as unknown as Prisma.InputJsonValue;
  }
  if (body.appearance !== undefined) {
    const appearance = validateLotteryAppearance(body.appearance);
    if ('error' in appearance) return appearance;
    data.appearance = appearance.appearance as unknown as Prisma.InputJsonValue;
  }
  return { data };
}

/** Les salons choisis existent sur le serveur ; aucun salon choisi passe. */
async function channelsExist(guildId: string, channelIds: Array<string | null>): Promise<boolean> {
  for (const channelId of channelIds) {
    if (channelId && !(await isGuildChannel(guildId, channelId))) return false;
  }
  return true;
}

export function createLotteriesRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId/lotteries';

  /** Réservé aux administrateurs ; `writesOnly` laisse passer les lectures. */
  const adminAccess = (writesOnly: boolean) => createMiddleware(async (c, next) => {
    if ((!writesOnly || c.req.method !== 'GET') && !c.var.effectiveAccess.canManageSettings) {
      return refuse(c, 403, 'lot_forbidden', 'Permissions insuffisantes');
    }
    await next();
  });
  const gate = [...guildRoute(client), adminAccess(true)] as const;

  const audit = (c: Context, guildId: string, action: string, details: string) => {
    const user = c.var.dashboardUser;
    return pushAudit(guildId, {
      user: `${user.username} (${user.userId})`,
      action,
      context: getGuildName(client, guildId),
      module: 'Loterie',
      eventType: 'Manuel',
      details,
      channelId: null,
    });
  };

  const findLottery = (guildId: string, lotteryId: string) =>
    prisma.lottery.findFirst({ where: { id: lotteryId, guildId } });

  router.put(`${base}/:lotteryId`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const current = await findLottery(guildId, c.req.param('lotteryId'));
      if (!current) return refuse(c, 404, 'lot_not_found', 'Loterie introuvable.');
      const body = (await readBody<LotteryBody>(c)) ?? {};

      if (current.status === 'DRAFT') {
        const read = await readDraftInput(c, client, guildId, body, current);
        if ('response' in read) return read.response;
        const { input } = read;
        await prisma.lottery.update({
          where: { id: current.id },
          data: {
            title: input.title,
            description: input.description,
            channelId: input.channelId,
            endsAt: input.endsAt,
            maxTicketsPerMember: input.maxTicketsPerMember,
            maxTickets: input.maxTickets,
            requestChannelId: input.requestChannelId,
            wheelAnimation: input.wheelAnimation,
            requiredRoleIds: input.requiredRoleIds,
            offers: input.offers as unknown as Prisma.InputJsonValue,
            prizes: input.prizes as unknown as Prisma.InputJsonValue,
            appearance: input.appearance as unknown as Prisma.InputJsonValue,
          },
        });
      } else if (current.status === 'OPEN') {
        // Des membres ont payé en lisant les offres et les lots : seuls le texte,
        // l'échéance, le salon des demandes, la roue et l'apparence (affaires du staff)
        // bougent encore.
        const text = validateLotteryText({ title: body.title ?? current.title, description: body.description ?? current.description });
        if ('error' in text) return refuseInput(c, text.error);
        // L'échéance n'est validée que si elle change : un tirage imminent ne doit pas
        // empêcher de corriger le titre.
        let endsAt = current.endsAt;
        if (body.endsAt !== undefined) {
          const schedule = validateLotteryEndsAt(body.endsAt, new Date());
          if ('error' in schedule) return refuseInput(c, schedule.error);
          endsAt = schedule.endsAt;
        }
        const requestChannelId = readChannel(body.requestChannelId, current.requestChannelId);
        if (!(await channelsExist(guildId, [requestChannelId]))) return refuse(c, 400, 'lot_bad_channel', 'Salon invalide.');
        const look = readOpenLook(body, current.offers);
        if ('error' in look) {
          return look.error === 'OFFERS_LOCKED'
            ? refuse(c, 409, 'lot_offers_locked', 'Les conditions des offres ne changent plus une fois la loterie ouverte.')
            : refuseInput(c, look.error);
        }
        const updated = await prisma.lottery.updateMany({
          where: { id: current.id, status: 'OPEN' },
          data: { ...text.text, endsAt, requestChannelId, wheelAnimation: readFlag(body.wheelAnimation, current.wheelAnimation), ...look.data },
        });
        if (updated.count === 0) return refuse(c, 409, 'lot_not_editable', 'Cette loterie ne peut plus être modifiée.');
        await refreshLotteryMessage(client, current.id);
        // Après l'annonce : l'événement y reprend son image.
        queueLotteryEventSync(client, current.id);
      } else {
        return refuse(c, 409, 'lot_not_editable', 'Cette loterie ne peut plus être modifiée.');
      }

      await audit(c, guildId, 'Modification d\'une loterie', `« ${current.title} » (${current.status})`);
      broadcastDashboardStateChange(guildId, 'lottery_updated');
      return send(c, { ok: true });
    } catch (err) {
      logger.error('LotteryAPI', 'Error updating lottery:', err);
      return fail(c, err, 'Erreur lors de la modification de la loterie.', 'LotteryAPI');
    }
  });

  router.post(`${base}/:lotteryId/publish`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const lottery = await findLottery(guildId, c.req.param('lotteryId'));
      if (!lottery) return refuse(c, 404, 'lot_not_found', 'Loterie introuvable.');
      // Un rôle a pu être déplacé au-dessus du bot depuis l'enregistrement du brouillon.
      if ((await blockedRoleIds(client, guildId, readStoredLotteryPrizes(lottery.prizes))).length > 0) {
        return refuse(c, 400, 'lot_bad_role', 'Le bot ne peut pas donner un des rôles choisis.');
      }

      const result = await publishLottery(client, lottery.id);
      if (!result.ok) return refuse(c, 409, lotteryErrorCode(result.reason), PUBLISH_REFUSALS[result.reason]);

      await audit(c, guildId, 'Publication d\'une loterie', `« ${lottery.title} » dans le salon ${lottery.channelId}`);
      broadcastDashboardStateChange(guildId, 'lottery_updated');
      return send(c, { ok: true });
    } catch (err) {
      logger.error('LotteryAPI', 'Error publishing lottery:', err);
      return fail(c, err, 'Erreur lors de la publication de la loterie.', 'LotteryAPI');
    }
  });

  router.post(`${base}/:lotteryId/draw`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const lottery = await findLottery(guildId, c.req.param('lotteryId'));
      if (!lottery) return refuse(c, 404, 'lot_not_found', 'Loterie introuvable.');
      if (!(await drawLottery(client, lottery.id))) return refuse(c, 409, 'lot_not_open', 'Cette loterie n\'est pas ouverte.');

      await audit(c, guildId, 'Tirage anticipé d\'une loterie', `« ${lottery.title} », ${lottery.ticketCount} tickets vendus`);
      broadcastDashboardStateChange(guildId, 'lottery_updated');
      return send(c, { ok: true });
    } catch (err) {
      logger.error('LotteryAPI', 'Error drawing lottery:', err);
      return fail(c, err, 'Erreur lors du tirage de la loterie.', 'LotteryAPI');
    }
  });

  router.post(`${base}/:lotteryId/cancel`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const lottery = await findLottery(guildId, c.req.param('lotteryId'));
      if (!lottery) return refuse(c, 404, 'lot_not_found', 'Loterie introuvable.');
      const result = await cancelLottery(client, lottery.id);
      if (!result.cancelled) return refuse(c, 409, 'lot_not_open', 'Cette loterie n\'est pas ouverte.');

      await audit(c, guildId, 'Annulation d\'une loterie', `« ${lottery.title} » : ${result.refunded} achats remboursés, ${result.failed} en échec`);
      broadcastDashboardStateChange(guildId, 'lottery_updated');
      return send(c, { refunded: result.refunded, failed: result.failed });
    } catch (err) {
      logger.error('LotteryAPI', 'Error cancelling lottery:', err);
      return fail(c, err, 'Erreur lors de l\'annulation de la loterie.', 'LotteryAPI');
    }
  });

  router.post(`${base}/:lotteryId/retry-prizes`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const lottery = await findLottery(guildId, c.req.param('lotteryId'));
      if (!lottery) return refuse(c, 404, 'lot_not_found', 'Loterie introuvable.');
      const pending = await retryLotteryPrizes(client, lottery.id);

      await audit(c, guildId, 'Nouvelle remise des lots d\'une loterie', `« ${lottery.title} » : ${pending} lot(s) toujours en attente`);
      broadcastDashboardStateChange(guildId, 'lottery_updated');
      return send(c, { pending });
    } catch (err) {
      logger.error('LotteryAPI', 'Error retrying lottery prizes:', err);
      return fail(c, err, 'Erreur lors de la remise des lots.', 'LotteryAPI');
    }
  });

  // Billet libre (payé hors de Discord) : le staff accepte ou refuse la demande d'un membre.
  for (const decision of ['accept', 'reject'] as const) {
    router.post(`${base}/:lotteryId/requests/:requestId/${decision}`, ...gate, async (c) => {
      const guildId = c.req.param('guildId');
      try {
        const lottery = await findLottery(guildId, c.req.param('lotteryId'));
        if (!lottery) return refuse(c, 404, 'lot_not_found', 'Loterie introuvable.');
        const result = await decideLotteryRequest(client, lottery.id, c.req.param('requestId'), decision === 'accept', c.var.dashboardUser.userId);
        if (result === 'not_pending') return refuse(c, 409, 'lot_request_not_pending', 'Cette demande a déjà été traitée.');
        if (result === 'closed') return refuse(c, 409, 'lot_not_open', 'Cette loterie n\'est pas ouverte.');
        if (result === 'limit') return refuse(c, 409, 'lot_request_limit', 'Ces tickets feraient dépasser la limite par membre.');
        if (result === 'sold_out') return refuse(c, 409, 'lot_request_sold_out', 'Ces tickets feraient dépasser le plafond de la loterie.');

        // Le service prévient déjà la page : la décision peut aussi venir du salon des demandes.
        await audit(c, guildId, decision === 'accept' ? 'Billet de loterie accepté' : 'Billet de loterie refusé', `« ${lottery.title} », demande ${c.req.param('requestId')}`);
        return send(c, { ok: true });
      } catch (err) {
        logger.error('LotteryAPI', 'Error deciding lottery request:', err);
        return fail(c, err, 'Erreur lors du traitement de la demande.', 'LotteryAPI');
      }
    });
  }

  // Gagnant qui ne peut pas recevoir son lot : seul son rang est tiré à nouveau.
  router.post(`${base}/:lotteryId/winners/:winnerId/reroll`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const lottery = await findLottery(guildId, c.req.param('lotteryId'));
      if (!lottery) return refuse(c, 404, 'lot_not_found', 'Loterie introuvable.');
      const result = await rerollLotteryWinner(client, lottery.id, c.req.param('winnerId'));
      if (result === 'not_pending') return refuse(c, 409, 'lot_winner_not_pending', 'Ce lot a déjà été remis.');
      if (result === 'no_candidate') return refuse(c, 409, 'lot_no_candidate', 'Plus aucun participant ne peut être tiré.');

      await audit(c, guildId, 'Nouveau tirage d\'un lot de loterie', `« ${lottery.title} », gagnant ${c.req.param('winnerId')}`);
      broadcastDashboardStateChange(guildId, 'lottery_updated');
      return send(c, { ok: true });
    } catch (err) {
      logger.error('LotteryAPI', 'Error rerolling lottery winner:', err);
      return fail(c, err, 'Erreur lors du nouveau tirage.', 'LotteryAPI');
    }
  });

  return router;
}
