/**
 * Boutique du serveur, payée en monnaie du bot, sur le site et sur Discord.
 *
 * Un achat se règle en une transaction : stock, utilisation du code promo,
 * débit conditionnel du solde et commande. La livraison (rôle, objets, XP,
 * abonnement) suit ; si elle échoue, le membre est remboursé. Une offre soumise
 * à validation reste payée en attente : refusée, elle est remboursée.
 *
 * Les règles d'une offre (rôles ou niveau requis, limite par membre) portent
 * sur le bénéficiaire, qui n'est l'acheteur que hors cadeau.
 */

import { EmbedBuilder, type Client, type Guild, type GuildMember } from 'discord.js';
import { kotboEventBus } from '@kotbo/core';
import { withoutCoinGain } from '../analytics/coinGainTracking.js';
import { Prisma, type ShopOffer, type ShopOrder, type ShopPromoCode } from '@prisma/client';
import {
  normalizeShopCode,
  normalizeShopOffer,
  SHOP_LIMITS,
  type ShopOfferError,
} from '@kotbo/shared';
import prisma from '../../utils/db.js';
import { notify } from '../notifications/notifyService.js';
import { logger } from '../../utils/logger.js';
import { isAutoGrantableRoleId } from '../../utils/adminLockPermissions.js';
import { resolveGuildLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';
import { adminSpawnItem } from '../features/economyService.js';
import { addXp } from '../progression/levelingService.js';
import { publishGuildSignal } from '../site/siteLive.js';
import { UserFacingError } from '../../utils/userFacingError.js';

export type ShopErrorCode =
  | ShopOfferError
  | 'shop_disabled'
  | 'economy_disabled'
  | 'leveling_disabled'
  | 'offer_missing'
  | 'order_missing'
  | 'order_decided'
  | 'out_of_stock'
  | 'limit_reached'
  | 'missing_role'
  | 'level_too_low'
  | 'already_owned'
  | 'already_subscribed'
  | 'not_giftable'
  | 'recipient_missing'
  | 'insufficient_funds'
  | 'invalid_code'
  | 'code_expired'
  | 'code_exhausted'
  | 'code_used'
  | 'code_not_applicable'
  | 'code_taken'
  | 'invalid_discount'
  | 'role_unmanageable'
  | 'item_missing'
  | 'delivery_failed'
  | 'subscription_missing'
  | 'too_many_offers'
  | 'too_many_codes';

export class ShopError extends UserFacingError {
  constructor(
    readonly code: ShopErrorCode,
    readonly status = 400,
  ) {
    super(code);
  }
}

// ─── Réglages ───────────────────────────────────────────────────────────────

export async function getShopSettings(guildId: string) {
  const row = await prisma.shopSettings.findUnique({ where: { guildId } });
  return row ?? { guildId, enabled: true, approvalChannelId: null, logChannelId: null, graceDays: 3, webShopEnabled: false, webShopTitle: null, webShopDescription: null, webShopAccentColor: null, webShopBannerUrl: null, webShopCustomCss: null };
}

const SNOWFLAKE = /^\d{17,20}$/;

export async function saveShopSettings(guildId: string, input: Record<string, unknown>) {
  const data: Prisma.ShopSettingsUpdateInput = {};
  if (typeof input.enabled === 'boolean') data.enabled = input.enabled;
  for (const key of ['approvalChannelId', 'logChannelId'] as const) {
    if (input[key] === null || input[key] === '') data[key] = null;
    else if (typeof input[key] === 'string' && SNOWFLAKE.test(input[key] as string)) data[key] = input[key] as string;
  }
  if (input.graceDays !== undefined) {
    const n = Math.floor(Number(input.graceDays));
    if (Number.isFinite(n)) data.graceDays = Math.min(SHOP_LIMITS.graceDays, Math.max(0, n));
  }
  if (typeof input.webShopEnabled === 'boolean') data.webShopEnabled = input.webShopEnabled;
  if ('webShopTitle' in input) data.webShopTitle = typeof input.webShopTitle === 'string' ? input.webShopTitle.trim().slice(0, 100) || null : null;
  if ('webShopDescription' in input) data.webShopDescription = typeof input.webShopDescription === 'string' ? input.webShopDescription.trim().slice(0, 400) || null : null;
  if ('webShopAccentColor' in input) {
    const color = typeof input.webShopAccentColor === 'string' ? input.webShopAccentColor.trim() : '';
    data.webShopAccentColor = /^#[0-9a-fA-F]{6}$/.test(color) ? color : null;
  }
  if ('webShopBannerUrl' in input) {
    const url = typeof input.webShopBannerUrl === 'string' ? input.webShopBannerUrl.trim().slice(0, 300) : '';
    data.webShopBannerUrl = /^https?:\/\//i.test(url) ? url : null;
  }
  if ('webShopCustomCss' in input) {
    data.webShopCustomCss = typeof input.webShopCustomCss === 'string' ? input.webShopCustomCss.slice(0, 4000) || null : null;
  }
  return prisma.shopSettings.upsert({
    where: { guildId },
    create: { ...(data as Omit<Prisma.ShopSettingsCreateInput, 'guildId'>), guildId },
    update: data,
  });
}

// ─── Offres ─────────────────────────────────────────────────────────────────

export async function listShopOffers(guildId: string, options: { includeDisabled?: boolean } = {}) {
  return prisma.shopOffer.findMany({
    where: { guildId, ...(options.includeDisabled ? {} : { enabled: true }) },
    orderBy: [{ sortOrder: 'asc' }, { createdAt: 'asc' }],
  });
}

export async function saveShopOffer(client: Client, guildId: string, id: string | null, raw: Record<string, unknown>): Promise<ShopOffer> {
  const existing = id ? await prisma.shopOffer.findFirst({ where: { id, guildId } }) : null;
  if (id && !existing) throw new ShopError('offer_missing', 404);
  const normalized = normalizeShopOffer({ ...(existing ?? {}), ...raw });
  if ('error' in normalized) throw new ShopError(normalized.error);
  const offer = normalized.offer;

  if (offer.roleId) {
    const guild = await resolveGuild(client, guildId);
    const role = guild?.roles.cache.get(offer.roleId) ?? (await guild?.roles.fetch(offer.roleId).catch(() => null));
    if (guild && (!role || !role.editable || role.managed || role.id === guild.id)) throw new ShopError('role_unmanageable');
  }
  if (offer.itemId) {
    const item = await prisma.rpgItem.findFirst({ where: { id: offer.itemId, OR: [{ guildId }, { guildId: null }] }, select: { id: true } });
    if (!item) throw new ShopError('item_missing');
  }

  if (existing) return prisma.shopOffer.update({ where: { id: existing.id }, data: offer });
  const total = await prisma.shopOffer.count({ where: { guildId } });
  if (total >= SHOP_LIMITS.offers) throw new ShopError('too_many_offers', 409);
  return prisma.shopOffer.create({ data: { ...offer, guildId, sortOrder: total } });
}

/**
 * Retire une offre. Un abonnement en cours n'est pas coupé net : l'offre est
 * masquée et les abonnés vont au bout de la période payée.
 */
export async function deleteShopOffer(guildId: string, id: string): Promise<'deleted' | 'disabled'> {
  const offer = await prisma.shopOffer.findFirst({ where: { id, guildId } });
  if (!offer) return 'deleted';
  const running = await prisma.shopSubscription.updateMany({
    where: { offerId: id, status: { in: ['ACTIVE', 'GRACE'] } },
    data: { cancelAtPeriodEnd: true },
  });
  if (running.count > 0) {
    await prisma.shopOffer.update({ where: { id }, data: { enabled: false } });
    return 'disabled';
  }
  await prisma.shopOffer.delete({ where: { id } });
  return 'deleted';
}

// ─── Codes promo ────────────────────────────────────────────────────────────

export async function listShopPromoCodes(guildId: string) {
  return prisma.shopPromoCode.findMany({ where: { guildId }, orderBy: { createdAt: 'desc' } });
}

export async function saveShopPromoCode(guildId: string, id: string | null, raw: Record<string, unknown>): Promise<ShopPromoCode> {
  const existing = id ? await prisma.shopPromoCode.findFirst({ where: { id, guildId } }) : null;
  if (id && !existing) throw new ShopError('invalid_code', 404);
  const code = raw.code !== undefined ? normalizeShopCode(raw.code) : existing?.code ?? null;
  if (!code) throw new ShopError('invalid_code');

  const percent = raw.percentOff !== undefined ? Number(raw.percentOff) : existing?.percentOff ?? null;
  const amount = raw.amountOff !== undefined ? Number(raw.amountOff) : existing?.amountOff ?? null;
  const percentOff = percent && Number.isFinite(percent) && percent > 0 ? Math.min(100, Math.floor(percent)) : null;
  const amountOff = !percentOff && amount && Number.isFinite(amount) && amount > 0 ? Math.min(SHOP_LIMITS.price, Math.floor(amount)) : null;
  if (!percentOff && !amountOff) throw new ShopError('invalid_discount');

  const maxUsesRaw = raw.maxUses !== undefined ? raw.maxUses : existing?.maxUses;
  const maxUses = maxUsesRaw === null || maxUsesRaw === undefined || maxUsesRaw === '' ? null : Math.max(1, Math.floor(Number(maxUsesRaw)) || 1);
  const expiresRaw = raw.expiresAt !== undefined ? raw.expiresAt : existing?.expiresAt;
  const expiresAt = expiresRaw ? new Date(expiresRaw as string) : null;
  const offerIds = Array.isArray(raw.offerIds)
    ? [...new Set(raw.offerIds.filter((v): v is string => typeof v === 'string' && /^[a-z0-9]{20,32}$/i.test(v)))].slice(0, SHOP_LIMITS.offers)
    : existing?.offerIds ?? [];

  const data = {
    code,
    percentOff,
    amountOff,
    maxUses,
    expiresAt: expiresAt && !Number.isNaN(expiresAt.getTime()) ? expiresAt : null,
    offerIds,
    enabled: typeof raw.enabled === 'boolean' ? raw.enabled : existing?.enabled ?? true,
  };
  try {
    if (existing) return await prisma.shopPromoCode.update({ where: { id: existing.id }, data });
    const total = await prisma.shopPromoCode.count({ where: { guildId } });
    if (total >= SHOP_LIMITS.promoCodes) throw new ShopError('too_many_codes', 409);
    return await prisma.shopPromoCode.create({ data: { ...data, guildId } });
  } catch (err) {
    if (err instanceof Prisma.PrismaClientKnownRequestError && err.code === 'P2002') throw new ShopError('code_taken', 409);
    throw err;
  }
}

export async function deleteShopPromoCode(guildId: string, id: string): Promise<void> {
  await prisma.shopPromoCode.deleteMany({ where: { id, guildId } });
}

// ─── Membres et éligibilité ─────────────────────────────────────────────────

async function resolveGuild(client: Client, guildId: string): Promise<Guild | null> {
  return client.guilds.cache.get(guildId) ?? (await client.guilds.fetch(guildId).catch(() => null));
}

async function resolveMember(client: Client, guildId: string, userId: string): Promise<GuildMember | null> {
  const guild = await resolveGuild(client, guildId);
  return guild ? guild.members.fetch(userId).catch(() => null) : null;
}

function signalShop(guildId: string, ...userIds: string[]) {
  publishGuildSignal(guildId, 'module:shop');
  for (const userId of new Set(userIds)) publishGuildSignal(guildId, `user:${userId}`);
}

// ─── Livraison, remboursement, décision du staff ────────────────────────────

const PERIOD_MS = 86_400_000;

async function deliverOrder(client: Client, offer: ShopOffer, order: ShopOrder, member: GuildMember): Promise<void> {
  const reason = m.x9_shop_reason_offer({ name: offer.name }, { locale: await localeOf(client, order.guildId) }).slice(0, 512);
  // Un rôle Administrateur ne s'achète pas : la livraison échoue et la commande est remboursée.
  if ((offer.kind === 'ROLE' || offer.kind === 'SUBSCRIPTION') && !isAutoGrantableRoleId(member.guild, offer.roleId!)) {
    throw new Error(`Rôle ${offer.roleId} non livrable : il donne la permission Administrateur`);
  }
  switch (offer.kind) {
    case 'ROLE': {
      await member.roles.add(offer.roleId!, reason);
      if (offer.durationDays) await extendRoleGrant(order.guildId, member.id, offer.roleId!, offer.durationDays, order.id);
      return;
    }
    case 'SUBSCRIPTION': {
      await member.roles.add(offer.roleId!, reason);
      const period = offer.durationDays ?? 30;
      const values = {
        roleId: offer.roleId!,
        price: offer.price,
        periodDays: period,
        status: 'ACTIVE' as const,
        nextChargeAt: new Date(Date.now() + period * PERIOD_MS),
        graceUntil: null,
        cancelAtPeriodEnd: false,
        endedAt: null,
      };
      await prisma.shopSubscription.upsert({
        where: { offerId_userId: { offerId: offer.id, userId: member.id } },
        create: { ...values, guildId: order.guildId, offerId: offer.id, userId: member.id },
        update: values,
      });
      return;
    }
    case 'ITEM':
      await adminSpawnItem(order.guildId, member.id, offer.itemId!, offer.quantity);
      return;
    case 'XP':
      await addXp(order.guildId, member.id, offer.quantity, client);
      return;
    case 'CUSTOM':
      return;
  }
}

/** Rôle temporaire : prolonge la durée en cours plutôt que d'en ouvrir une seconde. */
async function extendRoleGrant(guildId: string, userId: string, roleId: string, days: number, orderId: string): Promise<void> {
  const current = await prisma.shopRoleGrant.findFirst({ where: { guildId, userId, roleId, removedAt: null }, orderBy: { expiresAt: 'desc' } });
  const from = current && current.expiresAt.getTime() > Date.now() ? current.expiresAt.getTime() : Date.now();
  const expiresAt = new Date(from + days * PERIOD_MS);
  if (current) await prisma.shopRoleGrant.update({ where: { id: current.id }, data: { expiresAt, orderId } });
  else await prisma.shopRoleGrant.create({ data: { guildId, userId, roleId, orderId, expiresAt } });
}

/** Rembourse l'acheteur, rend le stock et l'utilisation du code. */
async function refundOrder(order: ShopOrder, reason: string, decidedBy: string | null): Promise<void> {
  await prisma.$transaction(async (tx) => {
    const updated = await tx.shopOrder.updateMany({
      where: { id: order.id, status: { not: 'REFUSED' } },
      data: { status: 'REFUSED', refusalReason: reason.slice(0, SHOP_LIMITS.note), decidedBy, decidedAt: new Date() },
    });
    if (updated.count === 0) return;
    if (order.price > 0) {
      const profile = await tx.rpgProfile.findUnique({ where: { guildId_userId: { guildId: order.guildId, userId: order.buyerId } }, select: { id: true } });
      if (profile) await withoutCoinGain(() => tx.rpgProfile.update({ where: { id: profile.id }, data: { balance: { increment: order.price } } }));
    }
    if (order.offerId) await tx.shopOffer.updateMany({ where: { id: order.offerId, stock: { not: null } }, data: { stock: { increment: 1 } } });
    if (order.promoCodeId) await tx.shopPromoCode.updateMany({ where: { id: order.promoCodeId, uses: { gt: 0 } }, data: { uses: { decrement: 1 } } });
  });
}

/** Le staff accepte (livraison) ou refuse (remboursement) une commande en attente. */
export async function decideShopOrder(client: Client, guildId: string, orderId: string, staffId: string, approve: boolean, reason?: unknown): Promise<ShopOrder> {
  const order = await prisma.shopOrder.findFirst({ where: { id: orderId, guildId } });
  if (!order) throw new ShopError('order_missing', 404);
  if (order.status !== 'PENDING') throw new ShopError('order_decided', 409);
  const settings = await getShopSettings(guildId);
  const motive = typeof reason === 'string' && reason.trim() ? reason.trim() : '';

  if (!approve) {
    await refundOrder(order, motive || 'refused', staffId);
    kotboEventBus.publish('shop:order-refused', {
      guildId,
      orderId: order.id,
      offerName: order.offerName,
      buyerId: order.buyerId,
      recipientId: order.recipientId,
      staffId,
      price: order.price,
      reason: motive,
      timestamp: Date.now(),
    });
    await notifyOrderDecision(client, order, false, motive);
    signalShop(guildId, order.buyerId, order.recipientId);
    return { ...order, status: 'REFUSED' };
  }

  const offer = order.offerId ? await prisma.shopOffer.findUnique({ where: { id: order.offerId } }) : null;
  const member = await resolveMember(client, guildId, order.recipientId);
  if (!member || (!offer && order.kind !== 'CUSTOM')) {
    await refundOrder(order, 'delivery_failed', staffId);
    throw new ShopError('delivery_failed');
  }
  // La décision se prend une fois : deux membres du staff qui cliquent en même temps
  // ne livrent pas deux fois.
  const claimed = await prisma.shopOrder.updateMany({ where: { id: order.id, status: 'PENDING' }, data: { status: 'COMPLETED', decidedBy: staffId, decidedAt: new Date() } });
  if (claimed.count === 0) throw new ShopError('order_decided', 409);
  try {
    if (offer) await deliverOrder(client, offer, order, member);
  } catch (err) {
    logger.warn('Shop', `Livraison impossible après validation (${guildId}/${order.id}) :`, err);
    await prisma.shopOrder.update({ where: { id: order.id }, data: { status: 'PENDING', decidedBy: null, decidedAt: null } });
    await refundOrder(order, 'delivery_failed', staffId);
    throw new ShopError('delivery_failed');
  }
  const done = { ...order, status: 'COMPLETED' as const, decidedBy: staffId, decidedAt: new Date() };
  await notifyOrderDecision(client, order, true, motive);
  await afterCompletion(client, guildId, settings.logChannelId, done);
  signalShop(guildId, order.buyerId, order.recipientId);
  return done;
}

export async function listShopOrders(guildId: string, options: { status?: 'PENDING' | 'COMPLETED' | 'REFUSED'; limit?: number } = {}) {
  return prisma.shopOrder.findMany({
    where: { guildId, ...(options.status ? { status: options.status } : {}) },
    orderBy: { createdAt: 'desc' },
    take: Math.min(200, Math.max(1, options.limit ?? 50)),
  });
}

// ─── Messages ───────────────────────────────────────────────────────────────

/** Montant suivi du nom de la monnaie du serveur. */
export async function formatShopPrice(guildId: string, amount: number): Promise<string> {
  const config = await prisma.economyConfig.findUnique({ where: { guildId }, select: { currencyName: true, currencyEmoji: true } });
  return [amount.toLocaleString('fr-FR'), config?.currencyEmoji, config?.currencyName ?? 'KotboCoins'].filter(Boolean).join(' ');
}

async function localeOf(client: Client, guildId: string): Promise<'fr' | 'en'> {
  const guild = client.guilds.cache.get(guildId);
  return (await resolveGuildLocale(guildId, guild?.preferredLocale)) === 'en' ? 'en' : 'fr';
}

/** MP au membre (messages privés fermés : rien à faire). */
async function notifyShopMember(guildId: string, userId: string, notification: { title: string; body: string }): Promise<void> {
  await notify({ guildId, userId, kind: 'community.shop', title: notification.title, message: notification.body.slice(0, 2000) }).catch(
    (err: unknown) => logger.debug('Shop', `Notification boutique non remise à ${userId} :`, err),
  );
}

async function notifyOrderDecision(client: Client, order: ShopOrder, approved: boolean, reason: string): Promise<void> {
  const locale = await localeOf(client, order.guildId);
  await notifyShopMember(order.guildId, order.buyerId, approved
    ? { title: m.shop_notify_approved_title({}, { locale }), body: m.shop_notify_approved_body({ name: order.offerName }, { locale }) }
    : {
        title: m.shop_notify_refused_title({}, { locale }),
        body: `${m.shop_notify_refused_body({ name: order.offerName, price: await formatShopPrice(order.guildId, order.price) }, { locale })}${reason ? `\n> ${reason.slice(0, 300)}` : ''}`,
      });
}

async function afterCompletion(client: Client, guildId: string, logChannelId: string | null, order: ShopOrder): Promise<void> {
  kotboEventBus.publish('shop:order-completed', {
    guildId,
    orderId: order.id,
    offerName: order.offerName,
    buyerId: order.buyerId,
    recipientId: order.recipientId,
    price: order.price,
    timestamp: Date.now(),
  });
  const locale = await localeOf(client, guildId);
  if (order.recipientId !== order.buyerId) {
    await notifyShopMember(order.guildId, order.recipientId, {
      title: m.shop_notify_gift_title({}, { locale }),
      body: m.shop_notify_gift_body({ name: order.offerName, buyer: `<@${order.buyerId}>` }, { locale }),
    });
  }
  if (!logChannelId) return;
  const channel = client.channels.cache.get(logChannelId);
  if (!channel?.isSendable()) return;
  const gift = order.recipientId !== order.buyerId ? m.shop_log_gift({ recipient: `<@${order.recipientId}>` }, { locale }) : '';
  await channel
    .send({
      embeds: [
        new EmbedBuilder()
          .setTitle(m.shop_log_title({}, { locale }))
          .setDescription(`${m.shop_log_body({ buyer: `<@${order.buyerId}>`, name: order.offerName, price: await formatShopPrice(guildId, order.price) }, { locale })}${gift ? `\n${gift}` : ''}`)
          .setTimestamp(order.createdAt),
      ],
      allowedMentions: { parse: [] },
    })
    .catch((err: unknown) => logger.debug('Shop', `Journal de vente non publié (${guildId}) :`, err));
}
