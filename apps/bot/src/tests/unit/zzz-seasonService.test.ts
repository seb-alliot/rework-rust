/**
 * Saisons : ce que les outils MCP et les pages du site lisent du classement.
 *
 * Préfixe `zzz-` : ce fichier remplace `cache` pour tout le process (`mock.module`
 * est global). Il doit charger après ses propres tests.
 */
import { describe, expect, test, mock, beforeEach } from 'bun:test';
import path from 'node:path';
import type { Guild } from 'discord.js';
import { completeModuleMock } from '../helpers/moduleMock.js';

const BLACKLIST_ROLE = '323456789012345678';

const STANDINGS = [
  { userId: 'a', level: 5, seasonXp: 900 },
  { userId: 'b', level: 12, seasonXp: 400 },
];
const SEASON = {
  id: 's1',
  guildId: 'g',
  status: 'ACTIVE',
  startDate: new Date('2026-11-01T00:00:00Z'),
  endDate: new Date('2026-12-01T00:00:00Z'),
  rewards: [],
  grantedRewards: null,
  tiers: null,
  stats: null,
};

const queryRaw = mock(async (strings: TemplateStringsArray, ..._values: unknown[]) => (
  strings.join('?').includes('COUNT(*)') ? [{ participants: STANDINGS.length, totalXp: 1300n }] : STANDINGS
));
const db = {
  levelingSeason: {
    findFirst: mock(async ({ where }: { where: { id?: string } }) => (where.id === undefined || where.id === SEASON.id ? SEASON : null)),
    findMany: mock(async () => [SEASON]),
  },
  memberDailyStat: {
    groupBy: mock(async () => [{ userId: 'a', _sum: { messagesCount: 12, voiceMinutes: 30 } }]),
  },
  $queryRaw: queryRaw,
};

function mockerModule(relatif: string, overrides: Record<string, unknown>): void {
  const source = path.resolve(import.meta.dir, `${relatif}.ts`);
  for (const suffixe of ['.ts', '.js']) {
    mock.module(path.resolve(import.meta.dir, `${relatif}${suffixe}`), () => completeModuleMock(source, overrides));
  }
}

let blacklist = { progressionBlacklistUserIds: [] as string[], progressionBlacklistRoleIds: [] as string[] };
mockerModule('../../utils/db', { default: db, prisma: db, prismaRead: db });
mockerModule('../../utils/cache', { getCachedGuild: mock(async () => blacklist) });

const { getSeasonLeaderboard, getSeasonsDashboardData } = await import('../../services/progression/seasonService.js');

/** Liste d'exclusion passée à la requête de classement (ou des totaux) : son seul paramètre tableau. */
function excludedInQuery(totals = false): unknown {
  const call = queryRaw.mock.calls.find((args) => (args[0] as unknown as string[]).join('?').includes('COUNT(*)') === totals);
  return call?.slice(1).find(Array.isArray);
}

/** Serveur dont `blacklisted` portent le rôle de la liste noire. */
function fakeGuild(blacklisted: string[]): Guild {
  const role = { members: new Map(blacklisted.map((id) => [id, { id }])) };
  return { id: 'g', roles: { cache: new Map([[BLACKLIST_ROLE, role]]) } } as unknown as Guild;
}

beforeEach(() => {
  queryRaw.mockClear();
});

describe('getSeasonLeaderboard', () => {
  test('saison en cours sans serveur sous la main : seuls les membres listés un à un sont écartés', async () => {
    blacklist = { progressionBlacklistUserIds: ['listé'], progressionBlacklistRoleIds: [BLACKLIST_ROLE] };
    await getSeasonLeaderboard('g', 's1', 10, null);
    expect(excludedInQuery()).toEqual(['listé']);
  });

  test('saison en cours : les porteurs de rôle de la liste noire sont écartés, comme à la clôture', async () => {
    blacklist = { progressionBlacklistUserIds: ['listé'], progressionBlacklistRoleIds: [BLACKLIST_ROLE] };
    await getSeasonLeaderboard('g', 's1', 10, fakeGuild(['porteur']));
    expect(excludedInQuery()).toEqual(['listé', 'porteur']);
  });

  test('saison en cours : classement calculé sur l\'XP gagnée depuis l\'ouverture', async () => {
    const board = await getSeasonLeaderboard('g', 's1', 10, null);
    expect(board.map((row) => [row.rank, row.userId, row.xp])).toEqual([[1, 'a', 900], [2, 'b', 400]]);
  });

  test('saison inconnue : classement vide', async () => {
    expect(await getSeasonLeaderboard('g', 'nope', 10, null)).toEqual([]);
  });
});

describe('getSeasonsDashboardData', () => {
  test('classement et totaux écartent les porteurs de rôle de la liste noire', async () => {
    blacklist = { progressionBlacklistUserIds: [], progressionBlacklistRoleIds: [BLACKLIST_ROLE] };
    await getSeasonsDashboardData('g', fakeGuild(['porteur']));
    expect(excludedInQuery()).toEqual(['porteur']);
    expect(excludedInQuery(true)).toEqual(['porteur']);
  });
});
