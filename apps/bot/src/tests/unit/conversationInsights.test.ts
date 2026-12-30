import { describe, expect, test, mock } from 'bun:test';
import path from 'node:path';

const mockDb = {};
const dbPath = path.resolve(import.meta.dir, '../../utils/db.ts');
const dbJsPath = path.resolve(import.meta.dir, '../../utils/db.js');
mock.module(dbPath, () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb }));
mock.module(dbJsPath, () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb }));

const { medianFromBuckets } = await import('../../services/analytics/conversationInsightsService');

const counts = (o: Partial<Record<string, number>>) => ({ answered: 0, unanswered: 0, delaySumSec: 0, under1m: 0, under5m: 0, under15m: 0, under1h: 0, under6h: 0, ...o });

describe('medianFromBuckets', () => {
  test('interpole dans la tranche qui contient la médiane', () => {
    // 10 réponses : 4 sous la minute, 6 entre 1 et 5 min → médiane à 1/6 de la 2e tranche.
    expect(medianFromBuckets(counts({ under1m: 4, under5m: 6 }))).toBe(100);
  });

  test('rien de répondu : pas de médiane', () => {
    expect(medianFromBuckets(counts({ unanswered: 3 }))).toBeNull();
  });
});
