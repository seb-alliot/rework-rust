import { describe, expect, test } from 'bun:test';
import { estimateSeaDaysLeft } from '@kotbo/shared';

const DAY = 86_400_000;
const NOW = Date.UTC(2026, 11, 22, 12);

describe('durée restante d une mer', () => {
  test('prolonge le rythme tenu depuis l ouverture', () => {
    expect(estimateSeaDaysLeft(NOW - 8 * DAY, 50, NOW)).toBe(8);
    expect(estimateSeaDaysLeft(NOW - 10 * DAY, 75, NOW)).toBe(4);
  });

  test('ne dit rien trop tôt, ni une fois la mer explorée', () => {
    expect(estimateSeaDaysLeft(NOW - DAY / 2, 20, NOW)).toBeNull();
    expect(estimateSeaDaysLeft(NOW - 5 * DAY, 3, NOW)).toBeNull();
    expect(estimateSeaDaysLeft(NOW - 5 * DAY, 100, NOW)).toBeNull();
  });
});
