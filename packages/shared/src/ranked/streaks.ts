/**
 * Palier visuel de la série (nombre de flammes affichées), de 0 à 5.
 * Purement cosmétique : le RP, lui, suit `streakMultiplier`.
 */
export function streakFlames(streakDays: number): number {
  const days = Math.max(0, Math.floor(streakDays || 0));
  if (days >= 100) return 5;
  if (days >= 30) return 4;
  if (days >= 14) return 3;
  if (days >= 7) return 2;
  if (days >= 3) return 1;
  return 0;
}
