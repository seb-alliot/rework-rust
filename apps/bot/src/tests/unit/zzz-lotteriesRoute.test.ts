/**
 * Routes dashboard des loteries.
 *
 * Préfixe `zzz-` : ce fichier remplace `lotteryService` et `panelMessage` pour tout le
 * process (`mock.module` est global). Il doit charger après les tests de ces modules.
 */
import { describe, expect, test, mock, beforeEach } from 'bun:test';
import path from 'node:path';
import type { Client } from 'discord.js';
import { DASHBOARD_ACCESS_ADMIN } from '../../api/shared.js';
import { completeModuleMock } from '../helpers/moduleMock.js';
import { dashboardCall, mockDashboardGate, setDashboardAccess } from '../helpers/honoDashboard.js';

const GUILD = '999999999999999999';
const CHANNEL = '333333333333333333';
const URL = `/api/dashboard/guilds/${GUILD}/lotteries`;

let lotteryRow: Record<string, unknown> | null = null;
let purchaseRows: Array<Record<string, unknown>> = [];
let drawnRows: Array<Record<string, unknown>> = [];
let winnerRows: Array<Record<string, unknown>> = [];
let entryRow: Record<string, unknown> | null = null;

const mockDb = {
  dashboardAuditLog: { create: mock(async (_args?: unknown) => ({})) },
  lottery: {
    create: mock(async (args: { data: Record<string, unknown> }) => ({ id: 'lot-1', ...args.data })),
    findFirst: mock(async (_args?: unknown) => lotteryRow),
    update: mock(async (_args?: unknown) => lotteryRow),
    updateMany: mock(async (_args?: unknown) => ({ count: 1 })),
    deleteMany: mock(async (_args?: unknown) => ({ count: 0 })),
    findMany: mock(async (_args?: unknown) => drawnRows),
  },
  lotteryEntry: {
    groupBy: mock(async (_args?: unknown) => []),
    findUnique: mock(async (_args?: unknown) => entryRow),
  },
  lotteryPurchase: {
    groupBy: mock(async (_args?: unknown) => []),
    findMany: mock(async (_args?: unknown) => purchaseRows),
  },
  lotteryWinner: {
    updateMany: mock(async (_args?: unknown) => ({ count: 0 })),
    findMany: mock(async (_args?: unknown) => winnerRows),
  },
  rpgItem: { findMany: mock(async (_args?: unknown) => [{ id: 'sword' }]) },
  economyConfig: { findUnique: mock(async (_args?: unknown) => ({ rpgEnabled: true })) },
};
for (const dbPath of ['../../utils/db.ts', '../../utils/db.js']) {
  mock.module(path.resolve(__dirname, dbPath), () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb }));
}

function mockModule(relative: string, implementation: Record<string, unknown>) {
  const source = path.resolve(__dirname, `${relative}.ts`);
  for (const suffix of ['.ts', '.js']) {
    mock.module(path.resolve(__dirname, `${relative}${suffix}`), () => completeModuleMock(source, implementation));
  }
}

const service = {
  publishLottery: mock(async (_client: unknown, _id: string): Promise<{ ok: boolean; reason?: string }> => ({ ok: true })),
  drawLottery: mock(async (_client: unknown, _id: string) => true),
  cancelLottery: mock(async (_client: unknown, _id: string) => ({ cancelled: true, refunded: 2, failed: 0 })),
  queueLotteryEventSync: mock((_client: unknown, _id: string) => {}),
  refreshLotteryMessage: mock(async (_client: unknown, _id: string) => {}),
  retryLotteryPrizes: mock(async (_client: unknown, _id: string) => 0),
  rerollLotteryWinner: mock(async (_client: unknown, _lotteryId: string, _winnerId: string): Promise<string> => 'rerolled'),
  decideLotteryRequest: mock(async (_client: unknown, _lotteryId: string, _requestId: string, _accept: boolean, _staffId: string): Promise<string> => 'accepted'),
};
mockModule('../../services/features/lotteryService', service);
mockModule('../../utils/panelMessage', { isGuildChannel: mock(async () => true) });

mockDashboardGate(DASHBOARD_ACCESS_ADMIN, { userId: 'user-1', username: 'Admin' });
const { createLotteriesRouter } = await import('../../api/routes/dashboard/lotteries.js');
const router = createLotteriesRouter({ guilds: { cache: new Map() } } as unknown as Client);

const inOneDay = () => new Date(Date.now() + 24 * 60 * 60 * 1000).toISOString();

/** Loterie ouverte enregistree, avec une offre en pieces et un lot. */
function openRow() {
  return {
    id: 'lot-1',
    guildId: GUILD,
    status: 'OPEN',
    title: 'Ancien titre',
    description: '',
    channelId: CHANNEL,
    endsAt: new Date(inOneDay()),
    maxTicketsPerMember: 10,
    requestChannelId: null,
    wheelAnimation: true,
    offers: [{ kind: 'COINS', coins: 100, tickets: 1 }],
    prizes: [{ kind: 'COINS', coins: 1000 }],
    appearance: {},
  };
}

beforeEach(() => {
  setDashboardAccess(DASHBOARD_ACCESS_ADMIN, { userId: 'user-1', username: 'Admin' });
  lotteryRow = null;
  purchaseRows = [];
  drawnRows = [];
  winnerRows = [];
  entryRow = null;
  for (const table of Object.values(mockDb)) for (const fn of Object.values(table)) fn.mockClear();
  for (const fn of Object.values(service)) fn.mockClear();
});

describe('routes des loteries', () => {

  test('une loterie ouverte coupe encore la roue', async () => {
    lotteryRow = { id: 'lot-1', guildId: GUILD, status: 'OPEN', title: 'T', description: '', endsAt: new Date(inOneDay()), requestChannelId: null, wheelAnimation: true };
    const { status } = await dashboardCall(router, 'PUT', `${URL}/lot-1`, { wheelAnimation: false });
    expect(status).toBe(200);
    const { data } = mockDb.lottery.updateMany.mock.calls[0][0] as { data: Record<string, unknown> };
    expect(data.wheelAnimation).toBe(false);
  });

  test('une loterie ouverte change encore de salon des demandes', async () => {
    lotteryRow = { id: 'lot-1', guildId: GUILD, status: 'OPEN', title: 'T', description: '', endsAt: new Date(inOneDay()), requestChannelId: null };
    const { status } = await dashboardCall(router, 'PUT', `${URL}/lot-1`, { requestChannelId: CHANNEL });
    expect(status).toBe(200);
    const { data } = mockDb.lottery.updateMany.mock.calls[0][0] as { data: Record<string, unknown> };
    expect(data.requestChannelId).toBe(CHANNEL);
  });

  test('un billet accepte au-dela du plafond de la loterie est refuse avec son code', async () => {
    lotteryRow = { id: 'lot-1', guildId: GUILD, status: 'OPEN', title: 'T' };
    service.decideLotteryRequest.mockImplementationOnce(async () => 'sold_out');
    const { status, body } = await dashboardCall(router, 'POST', `${URL}/lot-1/requests/req-1/accept`);
    expect(status).toBe(409);
    expect(body.code).toBe('lot_request_sold_out');
  });

  test('une loterie ouverte ne change que de texte et d echeance', async () => {
    lotteryRow = {
      id: 'lot-1',
      guildId: GUILD,
      status: 'OPEN',
      title: 'Ancien titre',
      description: '',
      channelId: CHANNEL,
      endsAt: new Date(inOneDay()),
      maxTicketsPerMember: 10,
      offers: [{ kind: 'COINS', coins: 100, tickets: 1 }],
      prizes: [{ kind: 'COINS', coins: 1000 }],
    };
    const { status } = await dashboardCall(router, 'PUT', `${URL}/lot-1`, { title: 'Nouveau titre' });
    expect(status).toBe(200);
    const { data } = mockDb.lottery.updateMany.mock.calls[0][0] as { data: Record<string, unknown> };
    expect(data.title).toBe('Nouveau titre');
    expect(data).not.toHaveProperty('offers');
    expect(service.refreshLotteryMessage).toHaveBeenCalled();
    expect(service.queueLotteryEventSync).toHaveBeenCalled();
  });

  test('une loterie ouverte refuse de changer les conditions de ses offres', async () => {
    lotteryRow = { ...openRow() };
    const { status, body } = await dashboardCall(router, 'PUT', `${URL}/lot-1`, { offers: [{ kind: 'COINS', coins: 1, tickets: 100 }] });
    expect(status).toBe(409);
    expect(body.code).toBe('lot_offers_locked');
    expect(mockDb.lottery.updateMany).not.toHaveBeenCalled();
  });

  test('une loterie ouverte change encore l apparence de ses boutons et de son annonce', async () => {
    lotteryRow = { ...openRow() };
    const offers = [{ kind: 'COINS', coins: 100, tickets: 1, button: { label: 'Je tente', style: 'success' } }];
    const appearance = { embedColor: '#F1C40F', imageUrl: 'https://exemple.fr/lot.png', mineButton: { label: 'Mes billets' } };
    const { status } = await dashboardCall(router, 'PUT', `${URL}/lot-1`, { offers, appearance });
    expect(status).toBe(200);
    const { data } = mockDb.lottery.updateMany.mock.calls[0][0] as { data: Record<string, unknown> };
    expect(data.offers).toEqual(offers);
    expect(data.appearance).toEqual(appearance);
    expect(service.refreshLotteryMessage).toHaveBeenCalled();
  });

  test('le titre d une loterie au tirage imminent se corrige sans toucher a l echeance', async () => {
    const endsAt = new Date(Date.now() + 2 * 60 * 1000);
    lotteryRow = { id: 'lot-1', guildId: GUILD, status: 'OPEN', title: 'Ancien', description: '', endsAt, maxTicketsPerMember: 10, requestChannelId: null, wheelAnimation: true };
    const { status } = await dashboardCall(router, 'PUT', `${URL}/lot-1`, { title: 'Corrige' });
    expect(status).toBe(200);
    const { data } = mockDb.lottery.updateMany.mock.calls[0][0] as { data: Record<string, unknown> };
    expect(data).toEqual({ title: 'Corrige', description: '', endsAt, requestChannelId: null, wheelAnimation: true });
  });

  test('une loterie tiree ne se modifie plus', async () => {
    lotteryRow = { id: 'lot-1', guildId: GUILD, status: 'DRAWN', title: 'T' };
    const { status, body } = await dashboardCall(router, 'PUT', `${URL}/lot-1`, { title: 'X' });
    expect(status).toBe(409);
    expect(body.code).toBe('lot_not_editable');
  });

  test('un refus de publication remonte avec son code', async () => {
    lotteryRow = { id: 'lot-1', guildId: GUILD, status: 'DRAFT', title: 'T', prizes: [] };
    service.publishLottery.mockImplementationOnce(async () => ({ ok: false, reason: 'NO_PRIZE' }));
    const { status, body } = await dashboardCall(router, 'POST', `${URL}/lot-1/publish`);
    expect(status).toBe(409);
    expect(body.code).toBe('lot_no_prize');
  });

  test('l annulation rend le bilan des remboursements', async () => {
    lotteryRow = { id: 'lot-1', guildId: GUILD, status: 'OPEN', title: 'T' };
    const { status, body } = await dashboardCall(router, 'POST', `${URL}/lot-1/cancel`);
    expect(status).toBe(200);
    expect(body).toEqual({ refunded: 2, failed: 0 });
  });

  test('nouveau tirage d un rang : le service ne tire que ce gagnant', async () => {
    lotteryRow = { id: 'lot-1', guildId: GUILD, status: 'DRAWN', title: 'T' };
    const { status } = await dashboardCall(router, 'POST', `${URL}/lot-1/winners/win-1/reroll`);
    expect(status).toBe(200);
    expect(service.rerollLotteryWinner.mock.calls[0].slice(1)).toEqual(['lot-1', 'win-1']);
    expect(mockDb.dashboardAuditLog.create).toHaveBeenCalled();
  });

  test('nouveau tirage refuse pour un lot deja remis', async () => {
    lotteryRow = { id: 'lot-1', guildId: GUILD, status: 'DRAWN', title: 'T' };
    service.rerollLotteryWinner.mockImplementationOnce(async () => 'not_pending');
    const { status, body } = await dashboardCall(router, 'POST', `${URL}/lot-1/winners/win-1/reroll`);
    expect(status).toBe(409);
    expect(body.code).toBe('lot_winner_not_pending');
  });

  test('nouveau tirage sans personne a tirer', async () => {
    lotteryRow = { id: 'lot-1', guildId: GUILD, status: 'DRAWN', title: 'T' };
    service.rerollLotteryWinner.mockImplementationOnce(async () => 'no_candidate');
    const { status, body } = await dashboardCall(router, 'POST', `${URL}/lot-1/winners/win-1/reroll`);
    expect(status).toBe(409);
    expect(body.code).toBe('lot_no_candidate');
  });

  test('nouveau tirage sur une loterie d un autre serveur : introuvable', async () => {
    const { status } = await dashboardCall(router, 'POST', `${URL}/lot-1/winners/win-1/reroll`);
    expect(status).toBe(404);
    expect(service.rerollLotteryWinner).not.toHaveBeenCalled();
  });

  test('accepter un billet libre passe par le service, avec le membre du staff', async () => {
    lotteryRow = { id: 'lot-1', guildId: GUILD, status: 'OPEN', title: 'T' };
    const { status } = await dashboardCall(router, 'POST', `${URL}/lot-1/requests/req-1/accept`);
    expect(status).toBe(200);
    expect(service.decideLotteryRequest.mock.calls[0].slice(1)).toEqual(['lot-1', 'req-1', true, 'user-1']);
  });

  test('un billet qui ferait depasser la limite est refuse avec son code', async () => {
    lotteryRow = { id: 'lot-1', guildId: GUILD, status: 'OPEN', title: 'T' };
    service.decideLotteryRequest.mockImplementationOnce(async () => 'limit');
    const { status, body } = await dashboardCall(router, 'POST', `${URL}/lot-1/requests/req-1/accept`);
    expect(status).toBe(409);
    expect(body.code).toBe('lot_request_limit');
  });

  test('une demande deja traitee ne se refuse pas deux fois', async () => {
    lotteryRow = { id: 'lot-1', guildId: GUILD, status: 'OPEN', title: 'T' };
    service.decideLotteryRequest.mockImplementationOnce(async () => 'not_pending');
    const { status, body } = await dashboardCall(router, 'POST', `${URL}/lot-1/requests/req-1/reject`);
    expect(status).toBe(409);
    expect(body.code).toBe('lot_request_not_pending');
    expect(service.decideLotteryRequest.mock.calls[0][3]).toBe(false);
  });
});
