import { beforeEach, describe, expect, mock, test } from 'bun:test';

// Appels $queryRaw dans l'ordre : créneaux, heures, auteurs.
let raws: unknown[][] = [];
let previousCount = 0;
const findMany = mock(async (_args: unknown) => [] as unknown[]);
const db = {
  $queryRaw: async () => raws.shift() ?? [],
  dashboardAuditLog: {
    count: async () => previousCount,
    findMany,
  },
  memberProfile: { findMany: async () => [{ userId: '123456789012345678', username: 'klay' }] },
};
mock.module('../../utils/db.js', () => ({ default: db, prisma: db, prismaRead: db }));

const { auditWhere, withActorIds } = await import('../../services/logs/logsQueryService.js');
const noFilters = { who: [], module: [], channel: [], q: '' };

beforeEach(() => { raws = []; previousCount = 0; findMany.mockClear(); });

describe('filtres', () => {
  test('source staff exclut Discord, source discord le sélectionne', () => {
    const d = new Date();
    expect(auditWhere('g', 'staff', noFilters, d, d).eventType).toEqual({ not: 'Discord' });
    expect(auditWhere('g', 'discord', noFilters, d, d).eventType).toBe('Discord');
  });
});

describe('auteur sans identifiant', () => {
  test('le pseudo connu reçoit son identifiant, le reste ne bouge pas', async () => {
    const r = await withActorIds('g', [{ user: 'klay' }, { user: 'inconnu' }, { user: 'Sam (223456789012345678)' }]);
    expect(r.map((e) => e.user)).toEqual(['klay (123456789012345678)', 'inconnu', 'Sam (223456789012345678)']);
  });
});

test('auteur connu par son seul pseudo : identifiant rajouté, les autres inchangés', async () => {
  const r = await withActorIds('g', [{ user: 'klay' }, { user: 'inconnu' }, { user: 'klay (999999999999999999)' }]);
  expect(r.map((e) => e.user)).toEqual(['klay (123456789012345678)', 'inconnu', 'klay (999999999999999999)']);
});
