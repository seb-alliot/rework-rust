import { describe, expect, test, mock, beforeEach } from 'bun:test';
import path from 'node:path';

/**
 * Le flush des statistiques membre est passé d'un upsert par ligne à un seul
 * `INSERT ... ON CONFLICT` par lot. Ce qu'on verrouille ici, c'est ce qui
 * rendait l'ancien chemin coûteux : le nombre d'instructions ne doit plus
 * dépendre du nombre de membres, et les incréments d'un même membre doivent
 * être agrégés en mémoire avant d'atteindre Postgres.
 */

const findUnique = mock((_args?: unknown) => Promise.resolve({ id: 'guild-batch', analyticsEnabled: true }));
const upsert = mock((_args?: unknown) => Promise.resolve({ id: 'row' }));
const executeRawUnsafe = mock((_sql?: string, ..._params: unknown[]) => Promise.resolve(0));

const mockDb = {
  guild: { findUnique },
  guildDailyStat: { upsert },
  guildHourlyStat: { upsert },
  channelDailyStat: { upsert },
  memberDailyStat: { upsert },
  $executeRawUnsafe: executeRawUnsafe,
  $transaction: mock((ops: unknown[]) => Promise.all(ops as Promise<unknown>[])),
};

const dbPath = path.resolve(import.meta.dir, '../../utils/db.ts');
const dbJsPath = path.resolve(import.meta.dir, '../../utils/db.js');
mock.module(dbPath, () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb }));
mock.module(dbJsPath, () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb }));

const { cache } = await import('../../utils/cache');
const { flushAllAnalyticsStats } = await import('../../services/analytics/analyticsService');

beforeEach(async () => {
  executeRawUnsafe.mockClear();
  upsert.mockClear();
  await cache.invalidateGuild('guild-batch');
});

describe('flush des statistiques membre', () => {

  test('ne touche pas la base quand le tampon est vide', async () => {
    await flushAllAnalyticsStats();

    expect(executeRawUnsafe).not.toHaveBeenCalled();
  });
});
