/** Charge de la cellule de suivi : bilan, résumé hebdomadaire, échéances, référents absents ou surchargés. */
import * as m from '../../lib/paraglide/messages.js';
import type { BotLocale } from '../../utils/i18n.js';
import { isCaseSubject } from './wellbeingCasePolicy.js';
import { DAY_MS } from './wellbeingPolicyShared.js';

// ── Bilan de la cellule ────────────────────────────────────────────────────

export interface CellStatsCase {
  status: string;
  severity: string;
  category: string;
  source: string;
  assigneeId: string | null;
  createdAt: Date;
  closedReason?: string | null;
  events: ReadonlyArray<{ type: string; toValue: string | null; createdAt: Date }>;
}

// ── Résumé hebdomadaire ────────────────────────────────────────────────────

/** Un résumé ne part qu'une fois par semaine et par serveur. */
export const DIGEST_INTERVAL_DAYS = 6;

/** Message privé du lundi : des chiffres, jamais de titre ni de personne. `null` s'il n'y a rien. */
export function weeklyDigestText(
  guildName: string,
  counts: { assigned: number; reviewsThisWeek: number; triage: number; criticalUnassigned: number; notesExpiring?: number },
  locale: BotLocale = 'fr',
): string | null {
  const opt = { locale };
  if (Object.values(counts).every((value) => !value)) return null;
  return [
    m.x10_wb_digest_header({ guildName }, opt),
    m.x10_wb_digest_assigned({ count: counts.assigned }, opt),
    m.x10_wb_digest_reviews({ count: counts.reviewsThisWeek }, opt),
    m.x10_wb_digest_triage({ count: counts.triage }, opt),
    m.x10_wb_digest_critical_unassigned({ count: counts.criticalUnassigned }, opt),
    ...(counts.notesExpiring ? [m.x10_wb_digest_notes_expiring({ count: counts.notesExpiring }, opt)] : []),
    ...(counts.assigned >= REFERENT_OVERLOAD_ACTIVE
      ? [m.x10_wb_digest_overload({ count: counts.assigned }, opt)]
      : []),
    m.x10_wb_digest_footer({}, opt),
  ].join('\n');
}

/**
 * Chiffres du résumé d'une personne de la cellule. Les dossiers qui la
 * concernent sont écartés, comme partout ailleurs (conflit d'intérêts).
 */
export function digestCounts(
  cases: ReadonlyArray<{ status: string; severity: string; source: string; assigneeId: string | null; subjectUserId: string | null; reviewAt: Date | null }>,
  memberId: string,
  now: Date,
  profileNotes: ReadonlyArray<{ subjectUserId: string; expiresAt: Date }> = [],
) {
  const visible = cases.filter((item) => item.status !== 'CLOSED' && !isCaseSubject(item.subjectUserId, memberId));
  const mine = visible.filter((item) => item.assigneeId === memberId);
  const weekEnd = now.getTime() + 7 * DAY_MS;
  return {
    assigned: mine.length,
    reviewsThisWeek: mine.filter((item) => item.reviewAt && item.reviewAt.getTime() <= weekEnd).length,
    triage: visible.filter((item) => item.source === 'DISCORD' && !item.assigneeId).length,
    criticalUnassigned: visible.filter((item) => item.severity === 'CRITICAL' && !item.assigneeId).length,
    notesExpiring: profileNotes.filter((note) => !isCaseSubject(note.subjectUserId, memberId) && note.expiresAt.getTime() <= weekEnd).length,
  };
}

/** Envoi hebdomadaire : le lundi, à partir de `hour` (UTC), une fois par semaine. */
export function weeklyDue(lastSentAt: Date | null, now: Date, hour: number): boolean {
  if (now.getUTCDay() !== 1 || now.getUTCHours() < hour) return false;
  return !lastSentAt || now.getTime() - lastSentAt.getTime() >= DIGEST_INTERVAL_DAYS * DAY_MS;
}

/** Le résumé part le lundi, à partir de 8 h (UTC), une fois par semaine. */
export function digestDue(lastSentAt: Date | null, now: Date): boolean {
  return weeklyDue(lastSentAt, now, 8);
}

// ── Mes échéances ──────────────────────────────────────────────────────────

export interface AgendaItem {
  caseId: string;
  kind: 'review' | 'task';
  dueAt: Date;
  overdue: boolean;
}

// ── Référent absent ────────────────────────────────────────────────────────

/** Absence en cours, prise en compte ou validée (une simple demande ne suffit pas). */
export function absenceActive(
  absence: { status: string; isVoid: boolean; endedAt: Date | null; startDate: Date; endDate: Date | null; isIndefinite: boolean },
  now: Date,
): boolean {
  if (!['APPROVED', 'ACKNOWLEDGED'].includes(absence.status) || absence.isVoid || absence.endedAt) return false;
  if (absence.startDate.getTime() > now.getTime()) return false;
  return absence.isIndefinite || !absence.endDate || absence.endDate.getTime() > now.getTime();
}

/** Qui reçoit la relance d'un dossier : le référent, ou son suppléant s'il est absent. */
export function reminderRecipient(assigneeId: string | null, absentIds: ReadonlySet<string>, backupUserId: string | null): string | null {
  if (!assigneeId) return null;
  if (absentIds.has(assigneeId) && backupUserId && backupUserId !== assigneeId) return backupUserId;
  return assigneeId;
}

// ── Charge des référents ───────────────────────────────────────────────────

/** Au-delà de ce nombre de dossiers actifs, un référent est signalé comme surchargé. */
export const REFERENT_OVERLOAD_ACTIVE = 8;

export interface ReferentLoad {
  userId: string;
  active: number;
  critical: number;
  overloaded: boolean;
}

