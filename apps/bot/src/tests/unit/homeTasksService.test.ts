import { describe, expect, mock, test } from 'bun:test';
import path from 'node:path';
import { compareHomeTasks, type HomeTask } from '@kotbo/contracts';

const prismaMock = {};

const moduleMocks: Array<[string, () => Record<string, unknown>]> = [
  ['../../utils/db', () => ({ default: prismaMock, prisma: prismaMock, prismaRead: prismaMock })],
  ['../../services/core/moduleGate', () => ({ getModuleStates: mock(async () => ({})) })],
  ['../../services/core/setupJourney', () => ({ computeSetupJourney: mock(async () => null) })],
];

for (const [relativePath, factory] of moduleMocks) {
  mock.module(path.resolve(import.meta.dir, `${relativePath}.ts`), factory);
  mock.module(path.resolve(import.meta.dir, `${relativePath}.js`), factory);
}

describe('compareHomeTasks', () => {
  const make = (partial: Partial<HomeTask>): HomeTask => ({
    key: 'suggestions_pending',
    severity: 'info',
    count: 1,
    href: '/',
    ...partial,
  });

  test('le plus grave passe devant, puis ce qui revient au lecteur, puis le plus ancien', () => {
    const sorted = [
      make({ key: 'suggestions_pending', severity: 'info', count: 40 }),
      make({ key: 'tickets_unclaimed', severity: 'warning', oldestAt: '2026-09-27T10:00:00.000Z' }),
      make({ key: 'ban_appeals_pending', severity: 'warning', oldestAt: '2026-09-20T10:00:00.000Z' }),
      make({ key: 'sanction_reports_missing', severity: 'warning', mine: 2, oldestAt: '2026-09-28T10:00:00.000Z' }),
      make({ key: 'bot_permissions', severity: 'critical' }),
    ].sort(compareHomeTasks);

    expect(sorted.map((item) => item.key)).toEqual([
      'bot_permissions',
      'sanction_reports_missing',
      'ban_appeals_pending',
      'tickets_unclaimed',
      'suggestions_pending',
    ]);
  });
});
