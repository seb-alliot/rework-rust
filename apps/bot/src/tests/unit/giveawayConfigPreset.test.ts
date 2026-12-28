import { describe, expect, test, mock } from 'bun:test';
import path from 'node:path';

/**
 * Ce qu'on réapplique d'une sauvegarde de réglages ne porte que des valeurs
 * encore valides : écrite il y a six mois, elle traverse des versions du
 * validateur.
 */

const mockDb = {};

const dbPath = path.resolve(import.meta.dir, '../../utils/db.ts');
const dbJsPath = path.resolve(import.meta.dir, '../../utils/db.js');
mock.module(dbPath, () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb }));
mock.module(dbJsPath, () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb }));

const { normalizeGiveawayConfigPatch } = await import('../../services/features/giveawayConfigService');

describe('normalizeGiveawayConfigPatch', () => {
  test('ne retient que les clefs reçues', () => {
    const patch = normalizeGiveawayConfigPatch({ minLevel: 5 });

    expect(patch.minLevel).toBe(5);
    expect('minAccountAgeDays' in patch).toBe(false);
    expect('managerRoleIds' in patch).toBe(false);
  });

  test('écarte les valeurs qu\'un réglage ne peut pas prendre', () => {
    const patch = normalizeGiveawayConfigPatch({
      managerRoleIds: ['123456789012345678', 'pas-un-role'],
      defaultChannelId: 'salon',
      clanBonusWeight: 1,
      embedColorActive: 'rouge',
    });

    expect(patch.managerRoleIds).toEqual(['123456789012345678']);
    expect(patch.defaultChannelId).toBeNull();
    // Un poids de 1 n'avantage personne : la case cochée le dirait pourtant.
    expect(patch.clanBonusWeight).toBe(2);
    expect(patch.embedColorActive).toBeUndefined();
  });
});
