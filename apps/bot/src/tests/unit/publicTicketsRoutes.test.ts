import { beforeEach, describe, expect, mock, test } from 'bun:test';
import path from 'node:path';
import type { Client } from 'discord.js';

const GUILD = '123456789012345678';
const TOKEN = 'tkt_0123456789abcdef';
const SECRET = 'secret-entrant';

type Data = Record<string, unknown>;
type Body = {
  enabled?: boolean;
  title?: string;
  guildId?: string;
  description: string;
  ticketTypes?: Data[];
  trackingToken: string;
  appended?: boolean;
  ticket?: Data;
};
const mockDb = {
  guild: { findUnique: mock(async (): Promise<Data | null> => null) },
  ticket: {
    create: mock(async (_args: { data: Data }) => ({ id: 'ckticket000000000001' })),
    findUnique: mock(async (): Promise<Data | null> => null),
    findFirst: mock(async (_args: { where: Data }): Promise<Data | null> => null),
    update: mock(async (_args: { data: Data }) => ({})),
  },
  ticketWebMessage: {
    create: mock(async ({ data }: { data: Data }) => ({ id: 'msg1', createdAt: new Date('2026-01-01T00:00:00Z'), ...data })),
  },
};
for (const ext of ['ts', 'js']) {
  mock.module(path.resolve(import.meta.dir, `../../utils/db.${ext}`), () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb }));
}

const { createPublicTicketsRouter } = await import('../../api/hono/routes/public/publicTickets.js');
const { customDomainScope } = await import('../../services/system/customDomain.js');

const client = { guilds: { cache: new Map() } } as unknown as Client;
const router = createPublicTicketsRouter(client);

// Une IP par appel : la limite par IP ne doit pas faire échouer les tests suivants.
let ip = 0;
async function call(method: string, url: string, body?: unknown, headers: Record<string, string> = {}) {
  ip += 1;
  const res = await router.request(url, {
    method,
    headers: { 'content-type': 'application/json', 'x-forwarded-for': `10.0.${Math.floor(ip / 250)}.${ip % 250}`, ...headers },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  return { status: res.status, body: (await res.json().catch(() => null)) as Body };
}

const guildRow = (extra: Data = {}) => ({
  id: GUILD,
  ticketWebFormEnabled: true,
  ticketTypes: [{ id: 'aide', label: 'Aide', emoji: '🆘' }],
  ticketEmbedTitle: null,
  ticketEmbedDesc: null,
  ticketInboundEmailEnabled: true,
  ticketInboundEmailSecret: SECRET,
  ...extra,
});

beforeEach(() => {
  for (const model of Object.values(mockDb)) for (const fn of Object.values(model)) fn.mockClear();
  mockDb.guild.findUnique.mockImplementation(async () => guildRow());
  mockDb.ticket.findUnique.mockImplementation(async () => null);
  mockDb.ticket.findFirst.mockImplementation(async () => null);
});

describe('formulaire web : informations', () => {
  const info = () => call('GET', `/api/public/tickets/${GUILD}/info`);

  test('refuse un identifiant invalide et un serveur inconnu', async () => {
    expect((await call('GET', '/api/public/tickets/a_b/info')).status).toBe(400);
    mockDb.guild.findUnique.mockImplementation(async () => null);
    expect((await info()).status).toBe(404);
  });

  test('accepte le lien personnalisé, sans tenir compte de la casse', async () => {
    const { status, body } = await call('GET', '/api/public/tickets/Mon-Serveur/info');
    expect(status).toBe(200);
    expect(body.guildId).toBe(GUILD);
    expect(mockDb.guild.findUnique.mock.calls[0] as unknown[]).toMatchObject([{ where: { ticketWebSlug: 'mon-serveur' } }]);
  });

  test("un domaine perso ne sert pas le lien personnalisé d'un autre serveur", async () => {
    const res = await customDomainScope.run(['999999999999999999'], () => call('GET', '/api/public/tickets/mon-serveur/info'));
    expect(res.status).toBe(404);
  });

  test('annonce le formulaire fermé, avec les catégories du serveur', async () => {
    mockDb.guild.findUnique.mockImplementation(async () => guildRow({ ticketWebFormEnabled: false }));
    const { status, body } = await info();
    expect(status).toBe(200);
    expect(body.enabled).toBe(false);
    expect(body.title).toBe('Ouvrir un ticket');
    expect(body.ticketTypes).toEqual([{ id: 'aide', name: 'Aide', description: '', emoji: '🆘' }]);
  });

  test('le titre du panneau Discord est débarrassé de son markdown, la description reste brute', async () => {
    mockDb.guild.findUnique.mockImplementation(async () => guildRow({
      ticketEmbedTitle: '## **Support** <:kotbo:111111111111111111>',
      ticketEmbedDesc: '**Gras**\n-# petit\n<script>alert(1)</script>',
    }));
    const { body } = await info();
    expect(body.title).toBe('Support');
    expect(body.description).toBe('**Gras**\n-# petit\n<script>alert(1)</script>');
  });
});

describe('suivi par jeton', () => {
  const ticket = (extra: Data = {}) => ({
    id: 't1', guildId: GUILD, userId: 'web:a@b.fr', username: 'Alex', requesterEmail: 'a@b.fr', reason: 'Souci', description: 'Détail',
    status: 'OPEN', source: 'WEB', createdAt: new Date('2026-01-01T00:00:00Z'), closedAt: null, webMessages: [], ...extra,
  });

  test('refuse un jeton trop court ou inconnu', async () => {
    expect((await call('GET', '/api/public/tickets/track/court')).status).toBe(400);
    expect((await call('GET', `/api/public/tickets/track/${TOKEN}`)).status).toBe(404);
  });

  test("rend le ticket sans exposer l'e-mail du demandeur", async () => {
    mockDb.ticket.findUnique.mockImplementation(async () => ticket());
    const { status, body } = await call('GET', `/api/public/tickets/track/${TOKEN}`);
    expect(status).toBe(200);
    expect(body.ticket).toMatchObject({ id: 't1', guildId: GUILD, status: 'OPEN' });
    expect(JSON.stringify(body)).not.toContain('a@b.fr');
  });
});
