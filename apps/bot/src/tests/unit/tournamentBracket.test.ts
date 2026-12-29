import { describe, expect, test } from 'bun:test';
import {
  seedOrder,
} from '../../services/features/tournament/bracket.js';

describe('moteur de tournoi', () => {
  test('ordre classique des têtes de série (1-16, 8-9, 4-13…)', () => {
    expect(seedOrder(16)).toEqual([1, 16, 8, 9, 4, 13, 5, 12, 2, 15, 7, 10, 3, 14, 6, 11]);
  });

});
