/** Date de fin d'un message collant : retiré une fois, puis muet même avant le passage du balayage. */
import { beforeEach, describe, expect, mock, test } from 'bun:test';
import path from 'node:path';

const now = new Date('2026-12-22T12:00:00Z');
let sticky: Record<string, unknown>;

const updateMany = mock(async ({ data }: { data: Record<string, unknown> }) => {
  if (!sticky.enabled) return { count: 0 };
  Object.assign(sticky, data);
  return { count: 1 };
});
const mockDb = {
  guild: { findUnique: mock(async () => null) },
  stickyMessage: {
    findMany: mock(async () => (sticky.enabled ? [{ ...sticky }] : [])),
    updateMany,
    update: mock(async ({ data }: { data: Record<string, unknown> }) => Object.assign(sticky, data)),
  },
};
for (const ext of ['ts', 'js']) {
  mock.module(path.resolve(import.meta.dir, `../../utils/db.${ext}`), () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb }));
}

const { parseStickyExpiry } = await import('../../services/features/stickyMessageService.js');

const supprime = mock(async () => undefined);

beforeEach(() => {
  sticky = { id: 's1', guildId: 'g1', channelId: 'c1', enabled: true, lastMessageId: 'm1', expiresAt: new Date(now.getTime() - 1000) };
  supprime.mockClear();
});

describe('parseStickyExpiry', () => {
  test('vide : pas de fin ; passée : refusée tant que le message est actif', () => {
    expect(parseStickyExpiry(null, true, now)).toEqual({ ok: true, expiresAt: null });
    expect(parseStickyExpiry('2026-12-24T12:00:00Z', true, now)).toEqual({ ok: true, expiresAt: new Date('2026-12-24T12:00:00Z') });
    expect(parseStickyExpiry('2026-12-20T12:00:00Z', true, now).ok).toBe(false);
    expect(parseStickyExpiry('2026-12-20T12:00:00Z', false, now).ok).toBe(true);
    expect(parseStickyExpiry('demain', false, now).ok).toBe(false);
  });
});
