/** Règles d'un dossier de suivi : visibilité, historique, pièces jointes, clôture et protocole de crise. */
import { createHash } from 'node:crypto';

/** La personne est-elle celle que le dossier concerne ? Elle ne le voit alors pas. */
export function isCaseSubject(subjectUserId: string | null, userId: string | null): boolean {
  return !!subjectUserId && !!userId && subjectUserId === userId;
}

// ── Historique ─────────────────────────────────────────────────────────────

// ── Historique chaîné ──────────────────────────────────────────────────────

export interface ChainedCaseEvent {
  caseId: string;
  type: string;
  actorId: string | null;
  actorName: string;
  fromValue: string | null;
  toValue: string | null;
  createdAt: Date;
}

/**
 * Empreinte d'une entrée d'historique, liée à la précédente : une entrée
 * modifiée ou retirée directement en base casse la suite des empreintes.
 */
export function caseEventHash(previousHash: string | null, event: ChainedCaseEvent): string {
  const fields = [previousHash ?? '', event.caseId, event.type, event.actorId ?? '', event.actorName,
    event.fromValue ?? '', event.toValue ?? '', event.createdAt.toISOString()];
  return createHash('sha256').update(JSON.stringify(fields)).digest('hex');
}

// ── Documents Google Drive ─────────────────────────────────────────────────

// ── Relances et signalements ───────────────────────────────────────────────

export function staleCutoff(now: Date, days: number): Date {
  return new Date(now.getTime() - days * 24 * 60 * 60 * 1000);
}

// ── Motif de clôture ───────────────────────────────────────────────────────

/** Comment un dossier se termine : le bilan les compte. */
export const CLOSE_REASONS = ['RESOLVED', 'REFERRED', 'NO_FOLLOWUP', 'DUPLICATE'] as const;

// ── Correction d'une note ──────────────────────────────────────────────────

/** Une note se corrige par son auteur, dans ce délai ; la version d'origine reste lisible. */
export const NOTE_EDIT_HOURS = 48;
