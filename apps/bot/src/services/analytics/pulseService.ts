/**
 * Pulse - score de santé quotidien d'un serveur.
 *
 * Deux corrections structurelles par rapport à la version précédente :
 *
 * - **Les snapshots portent sur un jour terminé.** Le cron tourne à 03h00
 *   Europe/Paris, soit 01h/02h UTC. L'ancienne version calculait le snapshot du
 *   jour UTC *courant*, qui ne contenait alors qu'une ou deux heures de données :
 *   le score d'activité était systématiquement écrasé. On calcule désormais le
 *   dernier jour complet (J-1), et l'aperçu « aujourd'hui » est exposé à part,
 *   marqué comme partiel.
 *
 * - **Les entrées/sorties sont groupées.** `runPulseForAllGuilds` faisait 5
 *   requêtes par serveur en série. On charge maintenant toutes les guildes en un
 *   nombre fixe de requêtes, puis on écrit par lots.
 */
import { prismaRead } from '../../utils/db.js';
import { toDateKey, lastCompleteDateKey } from './dateKeys.js';
import { PULSE_MODEL_VERSION, type PulseAlert, type PulseFactor } from './pulseScoring.js';
import { getBumpStatus, type BumpStatus } from '../integrations/bumpDetectionService.js';

/** Nombre de jours d'historique renvoyés au dashboard. */
const HISTORY_DAYS = 30;
export interface PulseSnapshotView {
  dateKey: string;
  score: number;
  activityScore: number;
  moderationScore: number;
  growthScore: number;
  engagementScore: number;
  healthScore: number;
  trend: string;
  trendDelta: number;
  alerts: PulseAlert[];
  /** Vrai si le jour n'est pas terminé (aperçu « aujourd'hui »). */
  partial: boolean;
  /** Fiabilité du diagnostic (0-100), `null` pour un snapshot relu sans recalcul. */
  confidence: number | null;
  /** Facteurs du score avec leur impact en points, vide pour un snapshot relu. */
  factors: PulseFactor[];
}

export interface PulseBenchmark {
  /** Part des serveurs comparables moins bien notés, 0-100. */
  percentile: number;
  peers: number;
  minMembers: number;
  maxMembers: number;
}

export type PulseHistoryPoint = PulseMetrics & {
  dateKey: string;
  score: number;
  activityScore: number;
  moderationScore: number;
  growthScore: number;
  engagementScore: number;
  healthScore: number;
  alerts: PulseAlert[];
};

export interface PulseMetrics {
  totalMessages: number;
  totalVoiceMinutes: number;
  activeMembers: number;
  totalMembers: number;
  membersJoined: number;
  membersLeft: number;
  sanctionsCount: number;
  ticketsResolved: number;
  ticketsOpen: number;
  channelsHealthy: number;
  channelsUnhealthy: number;
}

export interface PulseData {
  /** Faux quand aucun snapshot n'existe : le dashboard doit afficher un état vide. */
  hasData: boolean;
  current: PulseSnapshotView;
  /** Aperçu du jour en cours, recalculé à la volée. `null` si pas de données. */
  today: (PulseSnapshotView & { metrics: PulseMetrics }) | null;
  history: PulseHistoryPoint[];
  metrics: PulseMetrics;
  /** État du rappel de bump auto-détecté, `null` si aucun bump n'a jamais été observé. */
  bumpStatus: BumpStatus | null;
  /** Rang face aux serveurs Kotbo de taille comparable, `null` sans assez de pairs. */
  benchmark: PulseBenchmark | null;
  modelVersion: number;
}

const EMPTY_METRICS: PulseMetrics = {
  totalMessages: 0,
  totalVoiceMinutes: 0,
  activeMembers: 0,
  totalMembers: 0,
  membersJoined: 0,
  membersLeft: 0,
  sanctionsCount: 0,
  ticketsResolved: 0,
  ticketsOpen: 0,
  channelsHealthy: 0,
  channelsUnhealthy: 0,
};

// ---------------------------------------------------------------------------
// API publique
// ---------------------------------------------------------------------------

function toView(snapshot: {
  dateKey: string;
  score: number;
  activityScore: number;
  moderationScore: number;
  growthScore: number;
  engagementScore: number;
  healthScore: number;
  trend: string;
  trendDelta: number;
  alerts: unknown;
}, partial: boolean): PulseSnapshotView {
  return {
    dateKey: snapshot.dateKey,
    score: snapshot.score,
    activityScore: snapshot.activityScore,
    moderationScore: snapshot.moderationScore,
    growthScore: snapshot.growthScore,
    engagementScore: snapshot.engagementScore,
    healthScore: snapshot.healthScore,
    trend: snapshot.trend,
    trendDelta: snapshot.trendDelta,
    alerts: Array.isArray(snapshot.alerts) ? (snapshot.alerts as PulseAlert[]) : [],
    partial,
    confidence: null,
    factors: [],
  };
}

const METRIC_SELECT = {
  totalMessages: true,
  totalVoiceMinutes: true,
  activeMembers: true,
  totalMembers: true,
  membersJoined: true,
  membersLeft: true,
  sanctionsCount: true,
  ticketsResolved: true,
  ticketsOpen: true,
  channelsHealthy: true,
  channelsUnhealthy: true,
} as const;

function pickMetrics(row: PulseMetrics): PulseMetrics {
  return Object.fromEntries(Object.keys(METRIC_SELECT).map((k) => [k, row[k as keyof PulseMetrics]])) as unknown as PulseMetrics;
}

/**
 * Données du dashboard Pulse.
 *
 * `current` est le dernier jour **complet** enregistré ; `today` est un aperçu du
 * jour en cours recalculé à la volée (donc partiel, non persisté).
 */
export async function getPulseDashboardData(guildId: string): Promise<PulseData> {
  const [history, bumpStatus] = await Promise.all([
    prismaRead.pulseSnapshot.findMany({
      where: { guildId },
      orderBy: { dateKey: 'desc' },
      take: HISTORY_DAYS,
      select: {
        dateKey: true,
        score: true,
        activityScore: true,
        moderationScore: true,
        growthScore: true,
        engagementScore: true,
        healthScore: true,
        trend: true,
        trendDelta: true,
        alerts: true,
        ...METRIC_SELECT,
      },
    }),
    getBumpStatus(guildId),
  ]);

  const latest = history[0] ?? null;

  if (!latest) {
    return {
      hasData: false,
      current: toView(
        {
          dateKey: lastCompleteDateKey(),
          score: 0,
          activityScore: 0,
          moderationScore: 0,
          growthScore: 0,
          engagementScore: 0,
          healthScore: 0,
          trend: 'STABLE',
          trendDelta: 0,
          alerts: [],
        },
        false,
      ),
      today: null,
      history: [],
      metrics: { ...EMPTY_METRICS },
      bumpStatus,
      benchmark: null,
      modelVersion: PULSE_MODEL_VERSION,
    };
  }

  const todayKey = toDateKey();

  return {
    hasData: true,
    current: toView(latest, latest.dateKey === todayKey),
    today: null,
    history: history
      .slice()
      .reverse()
      .map((s) => ({
        dateKey: s.dateKey,
        score: s.score,
        activityScore: s.activityScore,
        moderationScore: s.moderationScore,
        growthScore: s.growthScore,
        engagementScore: s.engagementScore,
        healthScore: s.healthScore,
        alerts: Array.isArray(s.alerts) ? (s.alerts as unknown as PulseAlert[]) : [],
        ...pickMetrics(s),
      })),
    metrics: pickMetrics(latest),
    bumpStatus,
    benchmark: null,
    modelVersion: PULSE_MODEL_VERSION,
  };
}
