import { describe, expect, test } from 'bun:test';
import { alertText } from '../../services/staff/wellbeingAlertPolicy';
import { CASE_TRASH_DAYS, trashCutoff } from '../../services/staff/wellbeingRetentionPolicy';
import {
  isCaseSubject,
} from '../../services/staff/wellbeingCasePolicy';

const DAY = 24 * 60 * 60 * 1000;

describe('corbeille des dossiers', () => {
  test('un dossier reste 30 jours en corbeille avant la purge', () => {
    const now = new Date('2026-11-25T00:00:00Z');
    expect(CASE_TRASH_DAYS).toBe(30);
    expect(now.getTime() - trashCutoff(now).getTime()).toBe(30 * DAY);
  });

});

describe("conflit d'intérêts", () => {

  test("on n'ouvre pas de dossier sur soi-même : on ne pourrait plus le voir", () => {
    expect(isCaseSubject('u1', 'u1')).toBe(true);
    expect(isCaseSubject('u1', 'u2')).toBe(false);
    expect(isCaseSubject(null, 'u1')).toBe(false);
  });

});

describe("fin anticipée d'un accès d'urgence", () => {

  test("l'alerte de fin nomme qui a coupé l'accès", () => {
    const text = alertText('BREAK_GLASS', { actorId: '200000000000000001', stage: 'ended' });
    expect(text).toContain('<@200000000000000001>');
    expect(text).toContain('terminé');
  });
});

