/**
 * Seuils des alertes d'acquisition, réglés dans l'administration.
 * Les statistiques elles-mêmes sont servies par `rework-rust`.
 */

import prisma from '../../utils/db.js';

export interface AlertThresholds {
  monthlyChurnRatePct: number;
  largeServerChurnMembers: number;
  arrivalsDropPct: number;
  trialExpiringHours: number;
  churnRateWeeklyPercent?: number;
  trialConversionDropPercent?: number;
  onboardingCompletionMinPercent?: number;
  outOfTierMaxCount?: number;
}

const DEFAULT_THRESHOLDS: AlertThresholds = {
  monthlyChurnRatePct: 5.0,
  largeServerChurnMembers: 1000,
  arrivalsDropPct: 40.0,
  trialExpiringHours: 48,
  churnRateWeeklyPercent: 5.0,
  trialConversionDropPercent: 20.0,
  onboardingCompletionMinPercent: 40.0,
  outOfTierMaxCount: 10,
};

export async function getAlertThresholds(): Promise<{
  thresholds: AlertThresholds;
  recentAlerts: Array<{ key: string; lastFiredAt: Date; lastValue: number | null }>;
}> {
  const alertStates = await prisma.acquisitionAlertState.findMany().catch(() => []);

  const thresholds: AlertThresholds = { ...DEFAULT_THRESHOLDS };
  const recentAlerts: Array<{ key: string; lastFiredAt: Date; lastValue: number | null }> = [];

  for (const s of alertStates) {
    if (s.key === 'threshold:monthly_churn_rate' && s.lastValue !== null) {
      thresholds.monthlyChurnRatePct = s.lastValue;
    } else if (s.key === 'threshold:large_server_members' && s.lastValue !== null) {
      thresholds.largeServerChurnMembers = Math.round(s.lastValue);
    } else if (s.key === 'threshold:arrivals_drop_pct' && s.lastValue !== null) {
      thresholds.arrivalsDropPct = s.lastValue;
    } else if (s.key === 'threshold:trial_expiring_hours' && s.lastValue !== null) {
      thresholds.trialExpiringHours = Math.round(s.lastValue);
    } else if (s.key === 'threshold:churn_rate_weekly_percent' && s.lastValue !== null) {
      thresholds.churnRateWeeklyPercent = s.lastValue;
    } else if (s.key === 'threshold:trial_conversion_drop_percent' && s.lastValue !== null) {
      thresholds.trialConversionDropPercent = s.lastValue;
    } else if (s.key === 'threshold:onboarding_completion_min_percent' && s.lastValue !== null) {
      thresholds.onboardingCompletionMinPercent = s.lastValue;
    } else if (s.key === 'threshold:out_of_tier_max_count' && s.lastValue !== null) {
      thresholds.outOfTierMaxCount = Math.round(s.lastValue);
    } else {
      recentAlerts.push({ key: s.key, lastFiredAt: s.lastFiredAt, lastValue: s.lastValue });
    }
  }

  thresholds.churnRateWeeklyPercent = thresholds.churnRateWeeklyPercent ?? thresholds.monthlyChurnRatePct;
  thresholds.trialConversionDropPercent = thresholds.trialConversionDropPercent ?? 20.0;
  thresholds.onboardingCompletionMinPercent = thresholds.onboardingCompletionMinPercent ?? 40.0;
  thresholds.outOfTierMaxCount = thresholds.outOfTierMaxCount ?? 10;

  return { thresholds, recentAlerts };
}
