import { describe, expect, test } from 'bun:test';
import { buildMemberSearchWhere } from '@kotbo/database';

const NOW = new Date('2026-12-17T12:00:00Z');
const DAY = 86_400_000;
const ROLE_ID = '123456789012345678';

describe('buildMemberSearchWhere', () => {
  const base = { guildId: 'g1', page: 1, limit: 24, sortBy: 'lastSeenAt', sortOrder: 'desc' } as const;

  test('le rôle se lit dans l’instantané des rôles', () => {
    expect(buildMemberSearchWhere({ ...base, role: { kind: 'has', roleId: ROLE_ID } }).rolesSnapshot).toEqual({ has: ROLE_ID });
    expect(buildMemberSearchWhere({ ...base, role: { kind: 'none' } }).rolesSnapshot).toEqual({ isEmpty: true });
  });

  test('arrivée et dernière activité bornées', () => {
    const joinedAfter = new Date(NOW.getTime() - 7 * DAY);
    const lastSeenBefore = new Date(NOW.getTime() - 30 * DAY);
    const where = buildMemberSearchWhere({ ...base, joinedAfter, lastSeenBefore });
    expect(where.guildJoinedAt).toEqual({ gte: joinedAfter });
    expect(where.lastSeenAt).toEqual({ lt: lastSeenBefore });
  });

  test('les filtres existants sont gardés', () => {
    const where = buildMemberSearchWhere({ ...base, serverStatus: 'on_server', botFilter: 'exclude' });
    expect(where).toEqual({ guildId: 'g1', guildLeftAt: null, isBot: false });
  });
});
