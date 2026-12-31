/**
 * Télémétrie produit du dashboard : le serveur Rust la reçoit et l'enregistre, il reste ici sa purge.
 */

import { DASHBOARD_TELEMETRY_LIMITS } from '@kotbo/contracts';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';

const DAY_MS = 24 * 3600 * 1000;

function dateKeyOf(date: Date): string {
  return date.toISOString().slice(0, 10);
}

/** Purge au-delà de la rétention (180 jours). Appelée par le cron quotidien. */
export async function pruneDashboardTelemetry(now: Date = new Date()): Promise<void> {
  const cutoff = dateKeyOf(new Date(now.getTime() - DASHBOARD_TELEMETRY_LIMITS.retentionDays * DAY_MS));
  try {
    const [stats, visitors] = await Promise.all([
      prisma.dashboardTelemetryDailyStat.deleteMany({ where: { dateKey: { lt: cutoff } } }),
      prisma.dashboardTelemetryVisitor.deleteMany({ where: { dateKey: { lt: cutoff } } }),
    ]);
    if (stats.count + visitors.count > 0) {
      logger.info('DashboardTelemetry', `${stats.count} agrégats et ${visitors.count} visiteurs de plus de 180 jours purgés.`);
    }
  } catch (error) {
    logger.error('DashboardTelemetry', 'Purge de la télémétrie en échec :', error);
  }
}
