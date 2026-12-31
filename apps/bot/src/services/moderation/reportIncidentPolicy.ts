/**
 * Règles pures des signalements : regroupement en incidents et détection des
 * mauvais signalants. Sans base ni Discord, pour être testées seules.
 */

export const NOTIFY_LEVELS = ['OFF', 'HANDLED', 'VERDICT', 'DETAILED'] as const;
export type NotifyLevel = (typeof NOTIFY_LEVELS)[number];

export const ABUSE_ACTIONS = ['OFF', 'FLAG', 'BLOCK', 'WARN', 'TIMEOUT'] as const;
export type AbuseAction = (typeof ABUSE_ACTIONS)[number];

/** Bornes des raisons saisies par les membres (données non fiables). */
export const REPORT_REASON_MAX = 1000;
export const REFUSAL_NOTE_MAX = 500;

export function pickOne<T extends string>(list: readonly T[], value: unknown, fallback: T): T {
  return list.includes(value as T) ? (value as T) : fallback;
}

/** Raison d'un membre : espaces resserrés, longueur bornée. */
export function cleanReason(raw: string, max = REPORT_REASON_MAX): string {
  return raw.replace(/\s+/g, ' ').trim().slice(0, max);
}

export interface AbuseVerdict {
  /** Rien à faire, le seuil n'est pas atteint (ou la protection est coupée). */
  act: boolean;
  /** Le signalant ne peut plus signaler. */
  block: boolean;
  sanction: 'WARN' | 'TIMEOUT' | null;
}

/**
 * Décision après un refus : agit chaque fois que le nombre de refus dans la
 * fenêtre atteint un multiple du seuil, pour ne pas sanctionner à chaque refus
 * suivant ni laisser filer un récidiviste.
 */
export function reporterAbuseVerdict(action: AbuseAction, threshold: number, refusedInWindow: number): AbuseVerdict {
  const limit = Math.max(1, Math.floor(threshold));
  if (action === 'OFF' || refusedInWindow < limit || refusedInWindow % limit !== 0) {
    return { act: false, block: false, sanction: null };
  }
  return {
    act: true,
    block: action === 'BLOCK',
    sanction: action === 'WARN' || action === 'TIMEOUT' ? action : null,
  };
}
