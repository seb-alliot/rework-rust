import { describe, expect, test } from 'bun:test';
import { DEFAULT_ALERT_EVENTS, WELLBEING_ALERT_EVENTS, alertText } from '../../services/staff/wellbeingAlertPolicy';
import {
  ACCESS_REVIEW_DAYS,
  accessReviewDue,
  accessReviewMessage,
  shouldSendAccessReview,
} from '../../services/staff/wellbeingAccessPolicy';
import {
  CLOSED_CASE_RETENTION_DAYS,
  PURGE_NOTICE_DAYS,
  casePurgeDate,
  purgeNoticeCutoff,
  purgeWarnedCutoff,
} from '../../services/staff/wellbeingRetentionPolicy';

const DAY = 24 * 60 * 60 * 1000;
const NOW = new Date('2026-11-25T12:00:00Z');
const daysAgo = (days: number) => new Date(NOW.getTime() - days * DAY);

describe('effacement annoncé des dossiers fermés', () => {
  test('un dossier fermé est effacé un an après sa dernière modification', () => {
    const updatedAt = new Date('2026-01-10T00:00:00Z');
    expect(casePurgeDate(updatedAt).getTime() - updatedAt.getTime()).toBe(CLOSED_CASE_RETENTION_DAYS * DAY);
  });

  test("l'annonce part une semaine avant l'effacement", () => {
    expect(PURGE_NOTICE_DAYS).toBe(7);
    // Un dossier modifié avant cette date sera effacé dans 7 jours ou moins.
    expect(casePurgeDate(purgeNoticeCutoff(NOW)).getTime()).toBe(NOW.getTime() + 7 * DAY);
  });

  test("aucun dossier n'est effacé moins d'une semaine après son annonce", () => {
    // La purge n'efface qu'un dossier annoncé avant cette date : même un dossier
    // fermé depuis plus d'un an au déploiement garde sa semaine de préavis.
    expect(NOW.getTime() - purgeWarnedCutoff(NOW).getTime()).toBe(PURGE_NOTICE_DAYS * DAY);
  });

  test("l'alerte donne le nombre de dossiers, sans rien d'autre", () => {
    expect(WELLBEING_ALERT_EVENTS).toContain('PURGE_SOON');
    expect(DEFAULT_ALERT_EVENTS).toContain('PURGE_SOON');
    const text = alertText('PURGE_SOON', { actorId: '', caseCount: 3 });
    expect(text).toContain('3');
    expect(text).toContain('7');
  });
});

describe('revue périodique des accès', () => {
  const fresh = { createdAt: daysAgo(400), accessReviewedAt: daysAgo(3), accessReviewSentAt: null };

  test('due trente jours après la dernière confirmation, ou après la création', () => {
    expect(ACCESS_REVIEW_DAYS).toBe(30);
    expect(accessReviewDue(fresh, NOW)).toBe(false);
    expect(accessReviewDue({ ...fresh, accessReviewedAt: daysAgo(31) }, NOW)).toBe(true);
    expect(accessReviewDue({ ...fresh, accessReviewedAt: null, createdAt: daysAgo(10) }, NOW)).toBe(false);
  });

  test('le rappel part une fois, puis au plus tous les trente jours', () => {
    const due = { ...fresh, accessReviewedAt: daysAgo(40) };
    expect(shouldSendAccessReview(due, NOW)).toBe(true);
    expect(shouldSendAccessReview({ ...due, accessReviewSentAt: daysAgo(5) }, NOW)).toBe(false);
    expect(shouldSendAccessReview({ ...due, accessReviewSentAt: daysAgo(31) }, NOW)).toBe(true);
    expect(shouldSendAccessReview(fresh, NOW)).toBe(false);
  });

  test('le message liste la cellule et la direction, membres et rôles', () => {
    const names: Record<string, string> = { u1: 'alice', u2: 'bob', r1: '@Écoute', r2: '@Direction' };
    const text = accessReviewMessage('Mon serveur', {
      teamUserIds: ['u1'], teamRoleIds: ['r1'], directorUserIds: ['u2'], directorRoleIds: ['r2'],
    }, (id) => names[id] ?? id);
    for (const part of ['Mon serveur', 'alice', 'bob', '@Écoute', '@Direction']) expect(text).toContain(part);
  });

  test('une liste vide est dite vide plutôt que tue', () => {
    const text = accessReviewMessage('S', { teamUserIds: [], teamRoleIds: [], directorUserIds: [], directorRoleIds: [] }, (id) => id);
    expect(text).toContain('aucun');
  });
});

