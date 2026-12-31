/**
 * contentAnalyticsService.ts
 *
 * Lectures de la nouvelle page Analytics : stats de contenu, activité filtrée,
 * arbre des salons par catégorie, détail d'une catégorie, options de filtres.
 *
 * Toutes les fonctions prennent une période (clés de jour UTC, bornes
 * incluses) et, pour celles qui s'y prêtent, un périmètre : salons retenus,
 * membres retenus (rôle), membres exclus (staff).
 */

// ── Période et périmètre ───────────────────────────────────────────────────

export interface DateRange {
  start: string;
  end: string;
  /** Période de même longueur juste avant, pour les écarts. */
  prevStart: string;
  prevEnd: string;
  days: number;
}

const DAY_MS = 24 * 3600 * 1000;
export const keyOf = (d: Date) => d.toISOString().slice(0, 10);
export const addDays = (key: string, n: number) => keyOf(new Date(Date.parse(`${key}T00:00:00Z`) + n * DAY_MS));

/** `period` en jours (1 à 365) ou `startDate`/`endDate` (ISO ou datetime-local). */
export function parseRange(params: URLSearchParams, now = new Date()): DateRange {
  const startRaw = params.get('startDate');
  const endRaw = params.get('endDate');
  let start: string;
  let end: string;
  if (startRaw && endRaw && !Number.isNaN(Date.parse(startRaw)) && !Number.isNaN(Date.parse(endRaw))) {
    start = keyOf(new Date(startRaw));
    end = keyOf(new Date(endRaw));
    if (start > end) [start, end] = [end, start];
    // Au-delà d'un an, les requêtes par membre deviennent lourdes pour peu d'intérêt.
    if (Date.parse(end) - Date.parse(start) > 365 * DAY_MS) start = addDays(end, -365);
  } else {
    const period = Math.min(365, Math.max(1, Number.parseInt(params.get('period') ?? '30', 10) || 30));
    end = keyOf(now);
    start = addDays(end, -(period - 1));
  }
  const days = Math.round((Date.parse(end) - Date.parse(start)) / DAY_MS) + 1;
  return { start, end, prevEnd: addDays(start, -1), prevStart: addDays(start, -days), days };
}

// ── Activité filtrée ───────────────────────────────────────────────────────

export function dayKeys(start: string, end: string): string[] {
  const keys: string[] = [];
  for (let k = start; k <= end; k = addDays(k, 1)) keys.push(k);
  return keys;
}
