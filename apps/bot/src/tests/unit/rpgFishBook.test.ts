import { describe, expect, test } from 'bun:test';
import { normalizeFishBookReward } from '../../services/features/rpg/rpgFishBook.js';

describe('paliers du carnet de pêche', () => {

  test('la saisie d\'une récompense écarte un rôle invalide et borne les montants', () => {
    expect(normalizeFishBookReward({ coinReward: -1, xpReward: '50', clanPoints: 1e9, roleId: 'abc', itemName: '  ', titleId: 't1' })).toEqual({
      coinReward: 0,
      xpReward: 50,
      clanPoints: 100_000,
      itemName: null,
      roleId: null,
      titleId: 't1',
    });
  });
});
