import { describe, expect, test } from 'bun:test';
import { DEFAULT_MARKET_SETTINGS, marketSettings } from '@kotbo/shared';

describe('réglages effectifs du marché', () => {
  test('sans configuration, les valeurs d’origine', () => {
    expect(marketSettings(null)).toEqual({ ...DEFAULT_MARKET_SETTINGS });
  });

  test('une valeur hors bornes en base est ramenée dans les bornes', () => {
    const settings = marketSettings({ marketMaxDurationHours: 9_999, marketBidStepPercent: -3, marketDmEnabled: false });
    expect(settings.marketMaxDurationHours).toBe(168);
    expect(settings.marketBidStepPercent).toBe(0);
    expect(settings.marketDmEnabled).toBe(false);
  });
});
