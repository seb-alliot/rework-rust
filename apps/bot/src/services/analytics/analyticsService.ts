import { logger } from '../../utils/logger.js';
import { isAnalyticsCollectionEnabled } from './analyticsConsent.js';
import { buildBulkRow, flushBulk, type BulkRow, type BulkTarget } from './analyticsBulkFlush.js';

/**
 * Helper to get the date string (YYYY-MM-DD) in a specific timezone or UTC
 */
export const getDateKey = (date: Date = new Date()): string => {
  return date.toISOString().split('T')[0];
};

/**
 * Helper to get the current hour (0-23)
 */
export const getHourKey = (date: Date = new Date()): number => {
  return date.getUTCHours();
};

// ============================================================================
// BUFFERING HELPERS
// ============================================================================

/**
 * Tampon de compteurs d'une table des collectes du Wrapped : les incréments
 * d'une même clé s'additionnent en mémoire jusqu'au flush. Les clés sont des
 * identifiants et des dates, qui ne contiennent jamais « : ».
 */
function counterBuffer(target: BulkTarget) {
  const buffer = new Map<string, Record<string, number>>();
  return {
    add(keys: Array<string | number>, increments: Record<string, number>) {
      const key = keys.join(':');
      const counters = buffer.get(key) ?? {};
      for (const [col, value] of Object.entries(increments)) {
        counters[col] = (counters[col] || 0) + value;
      }
      buffer.set(key, counters);
    },
    async flush() {
      const entries = [...buffer.entries()];
      buffer.clear();
      const rows: BulkRow[] = [];
      for (const [key, data] of entries) {
        const keys = key.split(':').map((part, i) => (target.keys[i]?.type === 'int' ? Number(part) : part));
        const row = buildBulkRow(keys, target.counterColumns, data);
        if (row) rows.push(row);
      }
      await flushBulk(target, rows);
    },
  };
}

const memberGainBuffer = counterBuffer({
  label: 'MemberGainDailyStats',
  table: 'member_gain_daily_stats',
  keys: [
    { name: 'guildId', type: 'text' },
    { name: 'userId', type: 'text' },
    { name: 'dateKey', type: 'text' },
  ],
  counterColumns: ['xpGained', 'coinsGained', 'itemsCrafted', 'reactionsReceived'],
  timestamps: false,
});

// ============================================================================
// FLUSH PROCESSORS
// ============================================================================

/** Un flush déjà en vol est rejoint, pas doublé : sur une base lente ils s'empileraient. */
let flushInFlight: Promise<void> | null = null;

export async function flushAllAnalyticsStats(): Promise<void> {
  if (flushInFlight) return flushInFlight;

  flushInFlight = memberGainBuffer.flush()
    .catch((error) => {
      // Le minuteur appelle sans `await` : une exception qui remonterait ici
      // deviendrait un rejet non géré, donc un arrêt du bot.
      logger.error('Analytics', 'Error during analytics flush:', error);
    })
    .finally(() => {
      flushInFlight = null;
    });

  return flushInFlight;
}

/**
 * À 10 s, le flush repartait six fois par minute sur des compteurs à peine
 * remplis : Postgres passait plus de temps à ouvrir des transactions qu'à
 * écrire. À 60 s, les incréments d'un même membre s'agrègent en mémoire avant
 * d'atteindre la base. La contrepartie est la fenêtre de perte sur un crash
 * brutal — l'arrêt propre reste couvert par le `beforeExit` ci-dessous.
 */
const FLUSH_INTERVAL_MS =
  Number.parseInt(process.env.ANALYTICS_FLUSH_INTERVAL_MS ?? '60000', 10) || 60000;

const flushInterval = setInterval(() => {
  void flushAllAnalyticsStats();
}, FLUSH_INTERVAL_MS);

// Final flush on process exit
process.on('beforeExit', () => {
  clearInterval(flushInterval);
  void flushAllAnalyticsStats();
});

// ============================================================================
// SERVICE EXPORTS (BUFFERED API)
// ============================================================================

/** Compteurs quotidiens du Wrapped. XP et pièces : ni ajustement de staff ni transfert. */
export const trackMemberGain = async (
  guildId: string,
  userId: string,
  gain: { xpGained?: number; coinsGained?: number; itemsCrafted?: number; reactionsReceived?: number },
) => {
  if (!(await isAnalyticsCollectionEnabled(guildId))) return;
  memberGainBuffer.add([guildId, userId, getDateKey()], gain);
};
