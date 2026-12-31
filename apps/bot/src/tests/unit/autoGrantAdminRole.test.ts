import { isStaffGradeGrantable } from '../../utils/adminLockPermissions';
import { describe, expect, mock, test } from 'bun:test';
import path from 'node:path';

const GUILD = 'guild-1';

const joinRoleId: string | null = null;
const rewardRoleId = '';

const mockDb = {
  welcomeConfig: { findUnique: mock(async () => ({ guildId: GUILD, joinRoleId })) },
  raidProtectionConfig: { findUnique: mock(async () => null) },
  levelConfig: { findUnique: mock(async () => ({ guildId: GUILD, stackRewards: true })) },
  levelRoleReward: { findMany: mock(async () => [{ guildId: GUILD, level: 1, roleId: rewardRoleId }]) },
  workflowTemporaryRole: { findUnique: mock(async () => null), upsert: mock(async () => ({})) },
};
for (const ext of ['ts', 'js']) {
  mock.module(path.resolve(import.meta.dir, `../../utils/db.${ext}`), () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb }));
}

describe('isStaffGradeGrantable', () => {
  const role = (id: string, bits: bigint) => [id, { id, guild: { id: 'g' }, permissions: { bitfield: bits } }] as const;
  const guild = { id: 'g', roles: { cache: new Map([role('admin', 8n), role('mod', 4n), role('g', 0n)]) } } as never;

  test('un rôle Administrateur demande le réglage du propriétaire', () => {
    expect(isStaffGradeGrantable(guild, 'admin', false)).toBe(false);
    expect(isStaffGradeGrantable(guild, 'admin', true)).toBe(true);
    expect(isStaffGradeGrantable(guild, 'mod', false)).toBe(true);
    expect(isStaffGradeGrantable(guild, 'g', true)).toBe(false);
    expect(isStaffGradeGrantable(guild, 'inconnu', true)).toBe(false);
  });
});
