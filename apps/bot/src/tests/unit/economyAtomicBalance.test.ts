import { beforeEach, expect, mock, test } from 'bun:test';
import path from 'node:path';

type Profile = { id: string; guildId: string; userId: string; balance: number; rpgGuildId: string | null };

let profile: Profile;
let treasury: number;
let queue = Promise.resolve();

type BalanceWhere = { id: string; balance?: { gte?: number; lt?: number }; rpgGuildId?: string | null };
type BalanceData = { balance?: number | { decrement?: number; increment?: number } };

function matchesBalance(where: BalanceWhere): boolean {
  if (where.id !== profile.id) return false;
  if (where.balance?.gte !== undefined && profile.balance < where.balance.gte) return false;
  if (where.balance?.lt !== undefined && profile.balance >= where.balance.lt) return false;
  if ('rpgGuildId' in where && where.rpgGuildId !== profile.rpgGuildId) return false;
  return true;
}

function applyData({ balance }: BalanceData): void {
  if (typeof balance === 'number') {
    profile.balance = balance;
    return;
  }
  if (balance?.decrement !== undefined) profile.balance -= balance.decrement;
  if (balance?.increment !== undefined) profile.balance += balance.increment;
}

const rpgProfile = {
  findUnique: mock(async () => ({ ...profile, lastEnergyTick: new Date(), inventory: [] })),
  create: mock(async () => ({ ...profile })),
  update: mock(async ({ data }: { data: BalanceData }) => { applyData(data); return { ...profile }; }),
  updateMany: mock(async ({ where, data }: { where: BalanceWhere; data: BalanceData }) => {
    // Chaque écriture conditionnelle est atomique, comme en base.
    await Promise.resolve();
    if (!matchesBalance(where)) return { count: 0 };
    applyData(data);
    return { count: 1 };
  }),
};

const tx = {
  rpgProfile,
  rpgGuild: {
    update: mock(async ({ data }: { data: { treasury: { increment: number } } }) => { treasury += data.treasury.increment; return { level: 1, xp: treasury }; }),
  },
};

const alreadySeeded = { count: mock(async () => 1), createMany: mock(async () => ({ count: 0 })), findMany: mock(async () => []) };

const mockDb = {
  ...tx,
  economyConfig: { findUnique: mock(async () => ({ enabled: true, guildsEnabled: true })) },
  rpgGuild: {
    ...tx.rpgGuild,
    findUnique: mock(async () => ({ id: 'rpg-guild', level: 1, xp: 0, treasury })),
  },
  rpgItem: alreadySeeded,
  rpgMonster: alreadySeeded,
  rpgAdventureEvent: alreadySeeded,
  rpgRecipe: alreadySeeded,
  $transaction: mock(<T>(callback: (client: typeof tx) => Promise<T>): Promise<T> => {
    const run = queue.then(async () => {
      const snapshot = { ...profile };
      const treasurySnapshot = treasury;
      try {
        return await callback(tx);
      } catch (error) {
        profile = snapshot;
        treasury = treasurySnapshot;
        throw error;
      }
    });
    queue = run.then(() => undefined, () => undefined);
    return run;
  }),
};

for (const file of ['../../utils/db.ts', '../../utils/db.js']) {
  mock.module(path.resolve(import.meta.dir, file), () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb, upsertRetryingRace: (upsert: () => Promise<unknown>) => upsert() }));
}

const { creditBalance } = await import('../../services/features/economyService.js');

beforeEach(() => {
  profile = { id: 'p1', guildId: 'g1', userId: 'u1', balance: 100, rpgGuildId: 'rpg-guild' };
  treasury = 0;
  queue = Promise.resolve();
});

test("un gain s'ajoute au solde courant, sans effacer ce qui a bougé entre-temps", async () => {
  // Un transfert sortant pendant la partie :
  profile.balance -= 30;
  expect(await creditBalance('p1', 100)).toBe(170);
});
