import { describe, expect, test, mock } from 'bun:test';
import path from 'node:path';

type AlertEventArgs = { data: { ruleId: string; value: number } };
type AlertRuleUpdateArgs = { where: { id: string }; data: Record<string, unknown> };

const alertRules: Array<Record<string, unknown>> = [];
const ruleUpdate = mock(async (_args: AlertRuleUpdateArgs) => ({}));
const eventCreate = mock(async (_args: AlertEventArgs) => ({}));
const mockDb = {
  analyticsAlertRule: { findMany: mock(async () => alertRules), update: ruleUpdate },
  analyticsAlertEvent: { create: eventCreate },
  $transaction: mock(async (ops: Promise<unknown>[]) => Promise.all(ops)),
  guild: { findUnique: mock(async ({ where }: { where: { id: string } }) => ({ id: where.id, analyticsEnabled: true, language: 'fr' })) },
};
const dbPath = path.resolve(import.meta.dir, '../../utils/db.ts');
const dbJsPath = path.resolve(import.meta.dir, '../../utils/db.js');
mock.module(dbPath, () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb, upsertRetryingRace: (upsert: () => Promise<unknown>) => upsert() }));
mock.module(dbJsPath, () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb, upsertRetryingRace: (upsert: () => Promise<unknown>) => upsert() }));
const { computeNextRun, reportRange } = await import('../../services/analytics/analyticsReportService');

const NOW = Date.parse('2026-10-03T10:20:00Z');

describe('rapports', () => {
  test('hebdomadaire : prochain lundi 9 h, heure de Paris', () => {
    // 2026-10-03 est un samedi ; lundi 5 octobre 9 h à Paris = 7 h UTC.
    const next = computeNextRun({ frequency: 'weekly', weekday: 1, monthDay: 1, hour: 9 }, 'Europe/Paris', new Date(NOW));
    expect(next.toISOString()).toBe('2026-10-05T07:00:00.000Z');
  });

  test('mensuel : le jour choisi du mois suivant si celui du mois est passé', () => {
    const next = computeNextRun({ frequency: 'monthly', weekday: 1, monthDay: 1, hour: 9 }, 'UTC', new Date(NOW));
    expect(next.toISOString()).toBe('2026-11-01T09:00:00.000Z');
  });

  test('période couverte : 7 jours d’avant, ou le mois civil écoulé', () => {
    expect(reportRange('weekly', '2026-10-05')).toMatchObject({ start: '2026-09-28', end: '2026-10-04', days: 7 });
    expect(reportRange('monthly', '2026-10-01')).toMatchObject({ start: '2026-09-01', end: '2026-09-30', days: 30 });
  });

});
