/**
 * Moteur des tournois, sans base ni Discord : à partir des têtes de série et
 * des scores enregistrés, il recalcule tout le tableau (qui joue quel match,
 * qui avance, qui est éliminé) et le classement.
 *
 * Un score n'est retenu que si les deux joueurs enregistrés avec lui sont
 * toujours ceux du match : corriger un résultat en amont rend les matchs
 * suivants caducs sans rien avoir à effacer.
 */

import { seedOrder, winsNeeded } from '@kotbo/shared';

export { seedOrder, winsNeeded };

export const TOURNAMENT_FORMATS = ['SINGLE', 'DOUBLE', 'GROUPS'] as const;
export type TournamentFormat = (typeof TOURNAMENT_FORMATS)[number];
export const BEST_OF_VALUES = [1, 3, 5, 7] as const;

export type TournamentSettings = {
  format: TournamentFormat;
  bestOf: number;
  /** BO de la finale (grande finale en double élimination). null = même BO que le reste. */
  finalBestOf: number | null;
  /** Saisie du score de chaque manche, pas seulement des manches gagnées. */
  setDetail: boolean;
  /** Petite finale entre les perdants des demi-finales. */
  thirdPlace: boolean;
  /** 1 = joueurs seuls ; au-delà, équipes de cette taille, capitaine compris. */
  teamSize: number;
  groupCount: number;
  /** Qualifiés par poule pour la phase finale ; 0 = les poules suffisent. */
  groupQualifiers: number;
  /** 0 = pas de limite d'inscrits. */
  maxEntries: number;
};

type Entrant = { id: string; name: string; seed: number; members: string[] };

export type StoredResult = {
  stage: string;
  round: number;
  position: number;
  player1Id: string;
  player2Id: string;
  score1: number;
  score2: number;
  sets: unknown;
};

export type MatchStatus = 'waiting' | 'ready' | 'live' | 'done' | 'bye';

export type MatchView = {
  stage: string;
  round: number;
  position: number;
  number: number;
  bestOf: number;
  player1: Entrant | null;
  player2: Entrant | null;
  score1: number;
  score2: number;
  sets: [number, number][] | null;
  winner: 1 | 2 | null;
  status: MatchStatus;
};

export type GroupRow = { entrant: Entrant; rank: number; wins: number; losses: number; setsWon: number; setsLost: number };

export type StageView = {
  /** W, L, GF, P3, PO ou G0..Gn. */
  id: string;
  kind: 'bracket' | 'group';
  rounds: MatchView[][];
  table?: GroupRow[];
};

export type StandingRow = {
  entrant: Entrant;
  /** null = encore en lice. */
  placement: number | null;
  wins: number;
  losses: number;
  setsWon: number;
  setsLost: number;
};

const clampInt = (value: unknown, min: number, max: number, fallback: number) => {
  const n = Number(value);
  return Number.isInteger(n) ? Math.min(max, Math.max(min, n)) : fallback;
};
const isBestOf = (value: unknown): value is number => BEST_OF_VALUES.includes(Number(value) as 1);

/** Lit `Event.config.tournament`, rempli par l'éditeur : toute valeur absente ou fausse prend son défaut. */
export function readTournamentSettings(config: unknown): TournamentSettings {
  const root = config && typeof config === 'object' ? (config as Record<string, unknown>).tournament : null;
  const raw = (root && typeof root === 'object' ? root : {}) as Record<string, unknown>;
  return {
    format: TOURNAMENT_FORMATS.includes(raw.format as TournamentFormat) ? (raw.format as TournamentFormat) : 'SINGLE',
    bestOf: isBestOf(raw.bestOf) ? Number(raw.bestOf) : 3,
    finalBestOf: isBestOf(raw.finalBestOf) ? Number(raw.finalBestOf) : null,
    setDetail: raw.setDetail === true,
    thirdPlace: raw.thirdPlace === true,
    teamSize: clampInt(raw.teamSize, 1, 10, 1),
    groupCount: clampInt(raw.groupCount, 1, 16, 2),
    groupQualifiers: clampInt(raw.groupQualifiers, 0, 8, 2),
    maxEntries: clampInt(raw.maxEntries, 0, 256, 0),
  };
}

