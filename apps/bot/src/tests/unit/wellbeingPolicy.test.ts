import { describe, expect, test } from 'bun:test';
import {
  READ_ALERT_COOLDOWN_MS,
  alertText,
  cleanAlertEvents,
  shouldSendReadAlert,
} from '../../services/staff/wellbeingAlertPolicy';
import {
  idListChange,
} from '../../services/staff/wellbeingAccessPolicy';
import { CLOSED_CASE_RETENTION_DAYS, closedCaseCutoff } from '../../services/staff/wellbeingRetentionPolicy';

describe('idListChange', () => {
  test('sépare les ajouts et les retraits', () => {
    expect(idListChange(['a', 'b'], ['b', 'c'])).toEqual({ added: ['c'], removed: ['a'] });
  });

  test('une liste inchangée ne donne rien', () => {
    expect(idListChange(['a'], ['a'])).toEqual({ added: [], removed: [] });
  });
});

describe('closedCaseCutoff', () => {
  test('recule de la durée de conservation', () => {
    const now = new Date('2026-11-24T12:00:00Z');
    const cutoff = closedCaseCutoff(now);
    expect(now.getTime() - cutoff.getTime()).toBe(CLOSED_CASE_RETENTION_DAYS * 24 * 60 * 60 * 1000);
  });
});

describe('alertes de la cellule', () => {
  test('seuls les événements connus sont retenus, sans doublon', () => {
    expect(cleanAlertEvents(['BREAK_GLASS', 'TEAM_READ', 'BREAK_GLASS', 'INCONNU', 3])).toEqual(['BREAK_GLASS', 'TEAM_READ']);
    expect(cleanAlertEvents('BREAK_GLASS')).toEqual([]);
  });

  test("l'alerte nomme l'auteur sans rien dévoiler des dossiers", () => {
    const text = alertText('TEAM_READ', { actorId: '200000000000000001', caseCount: 3 });
    expect(text).toContain('<@200000000000000001>');
    expect(text).toContain('3');
  });

  test("l'activation d'un accès d'urgence donne le motif et l'échéance", () => {
    const expiresAt = new Date('2026-11-24T12:00:00Z');
    const text = alertText('BREAK_GLASS', { actorId: '1', reason: 'Enquête sur un signalement', expiresAt });
    expect(text).toContain('Enquête sur un signalement');
    expect(text).toContain(`<t:${Math.floor(expiresAt.getTime() / 1000)}:R>`);
  });

  test("une consultation n'est signalée qu'une fois par période, par personne", () => {
    const now = 1_000_000_000;
    expect(shouldSendReadAlert(undefined, now)).toBe(true);
    expect(shouldSendReadAlert(now - 1_000, now)).toBe(false);
    expect(shouldSendReadAlert(now - READ_ALERT_COOLDOWN_MS, now)).toBe(true);
  });

});

