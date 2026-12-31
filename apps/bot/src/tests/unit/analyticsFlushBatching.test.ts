import { describe, expect, test, mock, beforeEach, } from 'bun:test';
import path from 'node:path';

/**
 * Les flushes serveur/salon écrivaient un `upsert` par ligne dans une seule
 * transaction, et les quatre tables partaient en parallèle : sur un serveur
 * actif, Postgres refusait d'ouvrir la transaction (`P2028`) et le bot
 * tombait. On verrouille ici le chemin qui a remplacé ça : une instruction
 * `INSERT ... ON CONFLICT` par table et par lot, des flushes qui
 * s'enchaînent, et un flush en vol qui n'est jamais doublé par le minuteur.
 */

const findUnique = mock((_args?: unknown) => Promise.resolve({ id: 'guild-flush', analyticsEnabled: true }));
const upsert = mock((_args?: unknown) => Promise.resolve({ id: 'row' }));
const executeRawUnsafe = mock((_sql?: string, ..._params: unknown[]) => Promise.resolve(0));
const transaction = mock((ops: unknown[], _options?: unknown) =>
  Promise.all(ops as Promise<unknown>[]).then(() => undefined),
);

const mockDb = {
  guild: { findUnique },
  guildDailyStat: { upsert },
  guildHourlyStat: { upsert },
  channelDailyStat: { upsert },
  memberDailyStat: { upsert },
  $executeRawUnsafe: executeRawUnsafe,
  $transaction: transaction,
};

const dbPath = path.resolve(import.meta.dir, '../../utils/db.ts');
const dbJsPath = path.resolve(import.meta.dir, '../../utils/db.js');
mock.module(dbPath, () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb }));
mock.module(dbJsPath, () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb }));

const { cache } = await import('../../utils/cache');
const { flushBulk } = await import('../../services/analytics/analyticsBulkFlush');

const rawCallsFor = (table: string) =>
  executeRawUnsafe.mock.calls.filter(
    (call) => typeof call[0] === 'string' && call[0].includes(table),
  ) as Array<[string, ...unknown[]]>;

beforeEach(async () => {
  upsert.mockClear();
  executeRawUnsafe.mockClear();
  transaction.mockClear();
  await cache.invalidateGuild('guild-flush');
});

describe('flushBulk', () => {
  const target = {
    label: 'Test',
    table: 'test_stats',
    keys: [
      { name: 'guildId', type: 'text' as const },
      { name: 'dateKey', type: 'text' as const },
    ],
    counterColumns: ['n'],
  };

  test('fusionne deux lignes de même clé : Postgres rejetterait tout le lot', async () => {
    await flushBulk(target, [
      { keys: ['g', '2026-11-01'], counters: { n: 2 } },
      { keys: ['g', '2026-11-01'], counters: { n: 3 } },
    ]);

    const [, ...params] = rawCallsFor('test_stats')[0]!;
    expect(params).toEqual(['g', '2026-11-01', 5]);
  });

  test('écarte une clé coupée en trop de morceaux plutôt que de décaler le lot', async () => {
    await flushBulk(target, [
      { keys: ['g', '2026-11-01', 'reste'], counters: { n: 1 } },
      { keys: ['g', '2026-11-02'], counters: { n: 4 } },
    ]);

    const [, ...params] = rawCallsFor('test_stats')[0]!;
    expect(params).toEqual(['g', '2026-11-02', 4]);
  });

  test('sans horodatage, n\'écrit ni createdAt ni updatedAt', async () => {
    await flushBulk({ ...target, timestamps: false }, [{ keys: ['g', '2026-11-01'], counters: { n: 1 } }]);

    const [sql] = rawCallsFor('test_stats')[0]!;
    expect(sql).not.toContain('updatedAt');
    expect(sql).not.toContain('createdAt');
  });
});
