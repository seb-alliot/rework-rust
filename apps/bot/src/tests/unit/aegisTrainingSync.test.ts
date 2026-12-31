import { describe, expect, mock, test } from 'bun:test';

// Le service importe le module Discord et la base : on ne teste ici que la logique pure.
mock.module('../../utils/db.js', () => ({ default: {}, prisma: {}, prismaRead: {} }));

const { HEARTBEAT_STALE_MS, isStale, readTrainingSync } = await import('../../services/moderation/aegis/aegisTrainingSync');

const at = (msAgo: number) => new Date(Date.now() - msAgo).toISOString();
const state = (overrides: Record<string, unknown> = {}) => readTrainingSync({ status: 'IN_PROGRESS', startedAt: at(1000), heartbeatAt: at(1000), doneThrough: '200', current: { channelId: '300', name: 'général', before: '999' }, scanned: 50, queued: 40, ...overrides })!;

describe('aegisTrainingSync', () => {

  test('un état illisible est ignoré', () => {
    expect(readTrainingSync(null)).toBeNull();
    expect(readTrainingSync({ status: 'IN_PROGRESS' })).toBeNull();
  });

  test("un renvoi en cours dont plus rien n'écrit est interrompu, un renvoi terminé jamais", () => {
    expect(isStale(state())).toBe(false);
    expect(isStale(state({ heartbeatAt: at(HEARTBEAT_STALE_MS + 1000) }))).toBe(true);
    expect(isStale(state({ status: 'COMPLETED', heartbeatAt: at(HEARTBEAT_STALE_MS * 10) }))).toBe(false);
  });
});
