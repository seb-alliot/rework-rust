/** Conservation des dossiers de la cellule de suivi : effacement, préavis, corbeille et effacement anticipé. */
import { DAY_MS } from './wellbeingPolicyShared.js';

/** Durée de conservation d'un dossier fermé, comptée depuis sa dernière modification. */
export const CLOSED_CASE_RETENTION_DAYS = 365;

/** Un dossier fermé et inchangé avant cette date est supprimé. */
export function closedCaseCutoff(now: Date): Date {
  return new Date(now.getTime() - CLOSED_CASE_RETENTION_DAYS * DAY_MS);
}

/** Date d'effacement d'un dossier fermé, comptée depuis sa dernière modification. */
export function casePurgeDate(updatedAt: Date): Date {
  return new Date(updatedAt.getTime() + CLOSED_CASE_RETENTION_DAYS * DAY_MS);
}

/** La cellule est prévenue ce nombre de jours avant l'effacement d'un dossier fermé. */
export const PURGE_NOTICE_DAYS = 7;

/** Un dossier fermé modifié avant cette date sera effacé dans `PURGE_NOTICE_DAYS` jours ou moins. */
export function purgeNoticeCutoff(now: Date): Date {
  return closedCaseCutoff(new Date(now.getTime() + PURGE_NOTICE_DAYS * DAY_MS));
}

/** Seul un dossier annoncé avant cette date peut être effacé : le préavis est toujours tenu. */
export function purgeWarnedCutoff(now: Date): Date {
  return new Date(now.getTime() - PURGE_NOTICE_DAYS * DAY_MS);
}

// ── Corbeille et conflit d'intérêts ───────────────────────────────────────

/** Un dossier supprimé reste restaurable ce nombre de jours, puis il est purgé. */
export const CASE_TRASH_DAYS = 30;

/** Un dossier mis à la corbeille avant cette date est purgé. */
export function trashCutoff(now: Date): Date {
  return new Date(now.getTime() - CASE_TRASH_DAYS * DAY_MS);
}

/** Une demande d'effacement anticipé attend sa seconde clé ce nombre d'heures. */
export const PURGE_REQUEST_HOURS = 72;

