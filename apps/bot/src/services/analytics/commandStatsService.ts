/**
 * commandStatsService.ts
 *
 * Usage des commandes slash pour Analytics : un compteur par jour, commande
 * (« ticket ouvrir » avec sa sous-commande) et membre — utilisations,
 * échecs, durée cumulée. Tampon mémoire vidé en base toutes les 60 s par le
 * flush groupé commun. Suit `Guild.analyticsEnabled`.
 *
 * Lecture : totaux et écart avec la période d'avant, courbe jour par jour,
 * classement des commandes (utilisateurs distincts, taux d'échec, durée
 * moyenne, mini-courbe) et membres qui s'en servent le plus. Avant la
 * collecte par jour, seul existait un cumul sans date : il est rendu à part
 * (`allTime`) quand la période n'a encore rien.
 */

import { logger } from '../../utils/logger.js';
import { isAnalyticsCollectionEnabled } from './analyticsConsent.js';
import { buildBulkRow, flushBulk, type BulkRow, type BulkTarget } from './analyticsBulkFlush.js';

const SEP = '\u0001';
const COLUMNS = ['uses', 'errors', 'totalMs'] as const;
const FLUSH_INTERVAL_MS = Number.parseInt(process.env.ANALYTICS_FLUSH_INTERVAL_MS ?? '60000', 10) || 60000;
const buffer = new Map<string, { uses: number; errors: number; totalMs: number }>();
let timer: ReturnType<typeof setInterval> | null = null;

export interface CommandUsageEvent {
  guildId: string;
  commandName: string;
  userId: string;
  durationMs: number;
  success: boolean;
}

/** Nom affiché d'une commande : commande, groupe et sous-commande. */
export function commandLabel(name: string, group: string | null, sub: string | null): string {
  return [name, group, sub].filter(Boolean).join(' ').slice(0, 100);
}

export async function recordCommandUsage(event: CommandUsageEvent): Promise<void> {
  try {
    if (!(await isAnalyticsCollectionEnabled(event.guildId))) return;
    ensureFlusher();
    const key = [event.guildId, new Date().toISOString().slice(0, 10), event.commandName, event.userId].join(SEP);
    const cur = buffer.get(key) ?? { uses: 0, errors: 0, totalMs: 0 };
    cur.uses += 1;
    if (!event.success) cur.errors += 1;
    cur.totalMs += Math.max(0, Math.min(600_000, Math.round(event.durationMs)));
    buffer.set(key, cur);
    if (buffer.size >= 20_000) void flushCommandStats();
  } catch (err) {
    logger.warn('CommandStats', 'Usage de commande non compté :', err);
  }
}

const TARGET: BulkTarget = {
  label: 'CommandUsageDailyStats',
  table: 'command_usage_daily_stats',
  keys: [
    { name: 'guildId', type: 'text' },
    { name: 'dateKey', type: 'text' },
    { name: 'commandName', type: 'text' },
    { name: 'userId', type: 'text' },
  ],
  counterColumns: COLUMNS,
};

let inFlight: Promise<void> | null = null;

export async function flushCommandStats(): Promise<void> {
  if (inFlight) return inFlight;
  inFlight = (async () => {
    const entries = [...buffer.entries()];
    buffer.clear();
    const rows: BulkRow[] = [];
    for (const [key, data] of entries) {
      const row = buildBulkRow(key.split(SEP), COLUMNS, data);
      if (row) rows.push(row);
    }
    await flushBulk(TARGET, rows);
  })()
    .catch((err) => logger.error('CommandStats', 'Flush des commandes impossible :', err))
    .finally(() => {
      inFlight = null;
    });
  return inFlight;
}

function ensureFlusher(): void {
  if (timer) return;
  timer = setInterval(() => setTimeout(() => void flushCommandStats(), 15_000), FLUSH_INTERVAL_MS);
  if (typeof timer.unref === 'function') timer.unref();
  process.on('beforeExit', () => void flushCommandStats());
}

// ── Lecture ────────────────────────────────────────────────────────────────
