import { describe, expect, test } from 'bun:test';
import { extendedExpiry, minimumBid, unitPriceAllowed } from '../../services/economy/marketplacePolicy.js';

const NOW = new Date('2026-03-10T15:00:00Z');

describe('offres', () => {
  test('la première dépasse la mise de départ, les suivantes suivent le pas', () => {
    expect(minimumBid(100, null, 5)).toBe(101);
    expect(minimumBid(100, 1_000, 5)).toBe(1_050);
  });

  test('une surenchère vaut toujours au moins une pièce de plus', () => {
    expect(minimumBid(1, 3, 5)).toBe(4);
    expect(minimumBid(1, 1_000, 0)).toBe(1_001);
  });

  test('une offre de dernière minute repousse la fin, une offre précoce non', () => {
    const soon = new Date(NOW.getTime() + 60_000);
    const later = new Date(NOW.getTime() + 3_600_000);
    expect(extendedExpiry(soon, NOW, 5)).toEqual(new Date(NOW.getTime() + 300_000));
    expect(extendedExpiry(later, NOW, 5)).toEqual(later);
    expect(extendedExpiry(soon, NOW, 0)).toEqual(soon);
  });
});

test('les bornes de prix portent sur l’exemplaire, pas sur le lot', () => {
  const bounds = { marketMinUnitPrice: 10, marketMaxUnitPrice: 50 };
  expect(unitPriceAllowed(200, 10, bounds)).toBe(true);
  expect(unitPriceAllowed(50, 10, bounds)).toBe(false);
  expect(unitPriceAllowed(501, 10, bounds)).toBe(false);
});
