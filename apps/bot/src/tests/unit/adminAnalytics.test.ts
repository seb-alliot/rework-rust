/**
 * adminAnalytics.test.ts
 *
 * Seuils des alertes d'acquisition.
 */

import { describe, expect, it } from 'bun:test';
import { getAlertThresholds } from '../../services/analytics/adminAnalyticsService.js';

describe('adminAnalyticsService', () => {
  describe('alertThresholds', () => {
    it('lit les seuils par défaut', async () => {
      const { thresholds } = await getAlertThresholds();
      expect(thresholds.monthlyChurnRatePct).toBeDefined();
      expect(thresholds.largeServerChurnMembers).toBeDefined();
      expect(thresholds.arrivalsDropPct).toBeDefined();
    });
  });
});
