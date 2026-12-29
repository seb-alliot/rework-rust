/** Réglages de L'Archipel, et lecture de ce que demande la carte du dashboard. */

export const ARCHIPELAGO_SEA_SIZES = ['SMALL', 'MEDIUM', 'LARGE'] as const;
export type ArchipelagoSeaSize = (typeof ARCHIPELAGO_SEA_SIZES)[number];

/** Ambiances de mer. Chacune change les couleurs et une seule règle ; `SUNNY` n'en change aucune. */
export const ARCHIPELAGO_SEA_THEMES = ['SUNNY', 'ICE', 'MIST', 'CORAL', 'FIRE'] as const;
export type ArchipelagoSeaTheme = (typeof ARCHIPELAGO_SEA_THEMES)[number];

/** Ce qui rôde en mer et change de case avec le temps : les corsaires partout, un monstre par ambiance. */
export const ARCHIPELAGO_FOE_KINDS = ['CORSAIR', 'GHOST_SHIP', 'LAVA_SERPENT', 'ICE_GIANT', 'GIANT_CRAB'] as const;
export type ArchipelagoFoeKind = (typeof ARCHIPELAGO_FOE_KINDS)[number];

export interface ArchipelagoSettings {
  /** Taille des prochaines mers : celle en cours garde la sienne. */
  seaSize: ArchipelagoSeaSize;
  /** Salon des paliers d'exploration. `null` : le salon où l'on joue. */
  announceChannelId: string | null;
}

export const DEFAULT_ARCHIPELAGO_SETTINGS: ArchipelagoSettings = { seaSize: 'SMALL', announceChannelId: null };

export const isArchipelagoSeaSize = (value: unknown): value is ArchipelagoSeaSize =>
  (ARCHIPELAGO_SEA_SIZES as readonly unknown[]).includes(value);

const DAY_MS = 86_400_000;
/** En deçà, un premier jour très actif ou les cases du départ fausseraient tout. */
const ESTIMATE_FROM = { days: 1, percent: 5 } as const;

/** Jours qu'il reste au rythme tenu depuis l'ouverture, ou `null` s'il est trop tôt pour le dire. */
export function estimateSeaDaysLeft(startedAt: number, percent: number, now: number): number | null {
  const days = (now - startedAt) / DAY_MS;
  if (days < ESTIMATE_FROM.days || percent < ESTIMATE_FROM.percent || percent >= 100) return null;
  return Math.ceil((days * (100 - percent)) / percent);
}

/** Agrandissement maximal de la carte du dashboard. */
export const ARCHIPELAGO_ZOOM_MAX = 5;

/** Une part de la carte : son coin haut gauche en fraction de la carte, et combien de fois elle est agrandie. */
export type ArchipelagoChartArea = { x: number; y: number; zoom: number };

/** Lit `x,y,zoom`. `null` si c'est illisible ou si la zone sort de la carte. */
export function parseChartArea(value: string | undefined): ArchipelagoChartArea | null {
  const [x, y, zoom, ...rest] = (value ?? '').split(',').map((part) => (part.trim() === '' ? Number.NaN : Number(part)));
  if (rest.length > 0 || ![x, y, zoom].every(Number.isFinite)) return null;
  // Un arrondi au bord ne doit pas faire refuser une vue calée contre lui.
  const inside = (start: number) => start >= 0 && start <= 1 - 1 / zoom + 1e-6;
  return zoom >= 1 && zoom <= ARCHIPELAGO_ZOOM_MAX && inside(x) && inside(y) ? { x, y, zoom } : null;
}
