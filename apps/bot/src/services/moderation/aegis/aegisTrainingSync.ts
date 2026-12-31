/**
 * Renvoi de tout l'historique d'un serveur à AegisAI pour son entraînement.
 *
 * Lancé à la main depuis la console admin, et seulement pour les serveurs qui
 * ont accepté le partage (`trainingConsent`). Chaque salon, fil et post de
 * forum que le bot peut lire est relu depuis le premier message ; chaque
 * message envoyé suit les mêmes règles que le direct (`buildMessageJob`), mais
 * part en `trainingOnly` : rien n'est supprimé, sanctionné ni compté.
 *
 * La file AegisAI sert de tampon. Le parcours n'y ajoute rien tant qu'elle
 * dépasse `QUEUE_LOW_WATER` (le direct garde sa place) ni tant que l'API est
 * suspendue. Reprise : les salons sont parcourus par id croissant et l'état
 * (dernier salon terminé, dernier message lu du salon en cours) est écrit en
 * base ; un renvoi interrompu repart de là au lieu de tout relire.
 *
 * Le consentement est relu pendant le parcours : retiré, le renvoi s'arrête.
 */

/** Un renvoi dont l'état n'a pas bougé depuis ce délai est tenu pour interrompu. */
export const HEARTBEAT_STALE_MS = 2 * 60_000;

export type TrainingSyncStatus = 'PENDING' | 'IN_PROGRESS' | 'COMPLETED' | 'FAILED' | 'CANCELLED';

export type TrainingSyncState = {
  status: TrainingSyncStatus;
  startedAt: string;
  heartbeatAt: string;
  completedAt?: string;
  error?: string;
  /** Salons, fils et posts parcourus par id croissant : tous ceux ≤ cet id sont faits. */
  doneThrough: string | null;
  /** Salon en cours et dernier message lu (le parcours remonte le temps). */
  current: { channelId: string; name: string; before: string | null } | null;
  channelsTotal: number;
  channelsDone: number;
  channelsSkipped: number;
  /** Messages lus. */
  scanned: number;
  /** Messages mis en file pour AegisAI. */
  queued: number;
};

/** État lu en base, ou null s'il est absent ou illisible. */
export function readTrainingSync(raw: unknown): TrainingSyncState | null {
  if (!raw || typeof raw !== 'object') return null;
  const state = raw as Partial<TrainingSyncState>;
  if (typeof state.status !== 'string' || typeof state.startedAt !== 'string' || typeof state.heartbeatAt !== 'string') return null;
  return {
    status: state.status,
    startedAt: state.startedAt,
    heartbeatAt: state.heartbeatAt,
    completedAt: state.completedAt,
    error: state.error,
    doneThrough: typeof state.doneThrough === 'string' ? state.doneThrough : null,
    current: state.current && typeof state.current.channelId === 'string' ? state.current : null,
    channelsTotal: Number(state.channelsTotal) || 0,
    channelsDone: Number(state.channelsDone) || 0,
    channelsSkipped: Number(state.channelsSkipped) || 0,
    scanned: Number(state.scanned) || 0,
    queued: Number(state.queued) || 0,
  };
}

/** Un renvoi « en cours » dont plus rien n'écrit n'est en réalité interrompu. */
export function isStale(state: Pick<TrainingSyncState, 'status' | 'heartbeatAt'>, now = Date.now()): boolean {
  if (state.status !== 'IN_PROGRESS' && state.status !== 'PENDING') return false;
  return now - new Date(state.heartbeatAt).getTime() > HEARTBEAT_STALE_MS;
}

// ── Parcours ────────────────────────────────────────────────────────────────

export type StartOutcome = {
  /** Serveurs de ce processus dont le renvoi vient de démarrer ou de reprendre. */
  started: string[];
  /** Serveurs de ce processus dont un renvoi tourne déjà. */
  alreadyRunning: string[];
};
