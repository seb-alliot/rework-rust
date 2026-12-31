/**
 * Boutique : offres relues, remises, et règles d'accès d'une offre.
 */
import { describe, expect, mock, test } from 'bun:test';
import path from 'node:path';
import { discountedShopPrice, normalizeShopCode, normalizeShopOffer } from '@kotbo/shared';
import { completeModuleMock } from '../helpers/moduleMock.js';

const counts = { orders: 0, debits: 0, subscription: null as null | { status: string; endedAt?: Date } };
type OrderRow = { status: string; source: string; createdAt: Date; decidedAt?: Date | null };
const orderRows: OrderRow[] = [];
type OrderWhere = { status?: string | { in: string[] }; source?: { not: string }; createdAt?: { gt: Date }; decidedAt?: { gt: Date }; OR?: OrderWhere[] };
const matches = (o: OrderRow, w: OrderWhere = {}): boolean =>
  (w.status === undefined || (typeof w.status === 'string' ? o.status === w.status : w.status.in.includes(o.status)))
  && (w.source === undefined || o.source !== w.source.not)
  && (w.createdAt === undefined || o.createdAt > w.createdAt.gt)
  && (w.decidedAt === undefined || (!!o.decidedAt && o.decidedAt > w.decidedAt.gt))
  && (w.OR === undefined || w.OR.some((branch) => matches(o, branch)));
const offerRow: unknown = null;
mock.module('../../utils/db.js', () => {
  const db = {
    guild: { findUnique: async () => null },
    shopOrder: {
      count: async ({ where }: { where?: OrderWhere } = {}) => counts.orders + orderRows.filter((o) => matches(o, where)).length,
      create: async ({ data }: { data: OrderRow }) => { orderRows.push({ ...data, createdAt: new Date() }); return data; },
    },
    shopSubscription: {
      findUnique: async () => counts.subscription,
      findMany: async () => [{ id: 'sub1', guildId: 'g', userId: 'parti', offerId: 'offer1', roleId: 'role', price: 100, status: 'ACTIVE', cancelAtPeriodEnd: false, nextChargeAt: new Date(0), periodDays: 30 }],
      update: async () => ({}),
      upsert: async () => ({}),
      create: async () => ({}),
    },
    shopRoleGrant: { count: async () => 0, findMany: async () => [] },
    memberLevel: { findUnique: async () => null },
    shopSettings: { findUnique: async () => null },
    shopOffer: { findFirst: async () => offerRow, findUnique: async () => ({ id: 'offer1', name: 'VIP' }) },
    rpgProfile: { updateMany: async () => { counts.debits += 1; return { count: 1 }; } },
    $executeRaw: async () => 0,
    $transaction: (fn: (tx: unknown) => unknown) => fn(db),
  };
  return { default: db, prisma: db, prismaRead: db };
});
for (const [module, overrides] of [
  ['features/economyService', { getOrCreateRpgProfile: async () => ({ id: 'profil' }) }],
  ['core/moduleGate', { getModuleStates: async () => ({}) }],
] as const) {
  mock.module(`../../services/${module}.js`, () => completeModuleMock(path.resolve(import.meta.dir, `../../services/${module}.ts`), overrides));
}

const ROLE = '111111111111111111';

describe('offres', () => {
  test('un rôle est exigé pour vendre un rôle ou un abonnement', () => {
    expect(normalizeShopOffer({ kind: 'ROLE', name: 'VIP', price: 100 })).toEqual({ error: 'role_required' });
    expect(normalizeShopOffer({ kind: 'SUBSCRIPTION', name: 'VIP', price: 100, roleId: ROLE })).toEqual({ error: 'invalid_duration' });
    const ok = normalizeShopOffer({ kind: 'SUBSCRIPTION', name: 'VIP', price: 100, roleId: ROLE, durationDays: 30, giftable: true });
    expect('offer' in ok && ok.offer.giftable).toBe(false);
  });

  test('un changement de type ne laisse pas traîner les champs de l’ancien', () => {
    const res = normalizeShopOffer({ kind: 'XP', name: 'Boost', price: 50, roleId: ROLE, durationDays: 7, quantity: 500, itemId: 'abcdefghijklmnopqrstu' });
    expect('offer' in res && res.offer).toMatchObject({ roleId: null, durationDays: null, itemId: null, quantity: 500 });
  });

  test('une prestation passe toujours par le staff', () => {
    const res = normalizeShopOffer({ kind: 'CUSTOM', name: 'Emoji perso', price: 1000, requiresApproval: false });
    expect('offer' in res && res.offer.requiresApproval).toBe(true);
  });

  test('prix et bornes', () => {
    expect(normalizeShopOffer({ kind: 'XP', name: 'x', price: 'abc', quantity: 1 })).toEqual({ error: 'invalid_price' });
    const res = normalizeShopOffer({ kind: 'XP', name: 'x', price: -5, quantity: 1, imageUrl: 'javascript:alert(1)', requiredRoleIds: [ROLE, ROLE, 'nope'] });
    expect('offer' in res && res.offer).toMatchObject({ price: 0, imageUrl: null, requiredRoleIds: [ROLE] });
  });
});

describe('codes promo', () => {
  test('code normalisé', () => {
    expect(normalizeShopCode(' noel-2026 ')).toBe('NOEL-2026');
    expect(normalizeShopCode('a')).toBeNull();
    expect(normalizeShopCode('code avec espace')).toBeNull();
  });

  test('remise jamais négative, pourcentage arrondi au profit du membre', () => {
    expect(discountedShopPrice(99, { percentOff: 10, amountOff: null })).toBe(89);
    expect(discountedShopPrice(100, { percentOff: null, amountOff: 250 })).toBe(0);
    expect(discountedShopPrice(100, null)).toBe(100);
  });
});
