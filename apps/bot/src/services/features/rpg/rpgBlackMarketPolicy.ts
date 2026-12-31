/**
 * Règles pures du marché noir : planification de la fenêtre d'ouverture et tirage des
 * offres. Aucun accès base ni Discord ici, pour que ces décisions - les seules qui
 * pèsent sur l'équilibrage - restent vérifiables en test unitaire.
 */

/** Bornes de sécurité : une config saisie de travers ne doit pas figer ou emballer le cycle. */
export const INTERVAL_DAYS_RANGE = { min: 1, max: 365 } as const;
export const DURATION_MIN_RANGE = { min: 15, max: 24 * 60 } as const;
export const OFFER_COUNT_RANGE = { min: 1, max: 25 } as const;
export const MAX_QUANTITY_RANGE = { min: 1, max: 99 } as const;
export const DISCOUNT_RANGE = { min: 1, max: 90 } as const;

export function clampInt(value: number, range: { min: number; max: number }, fallback: number): number {
  if (!Number.isFinite(value)) return fallback;
  return Math.min(range.max, Math.max(range.min, Math.trunc(value)));
}
