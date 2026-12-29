import { describe, expect, test } from 'bun:test';
import {
  DEFAULT_ALERT_EVENTS,
  WELLBEING_ALERT_EVENTS,
  alertText,
} from '../../services/staff/wellbeingAlertPolicy';
import { caseEventHash } from '../../services/staff/wellbeingCasePolicy';
import {
  generateTrackingCode,
  normalizeTrackingCode,
  trackingCodeHash,
  trackingStatus,
} from '../../services/staff/wellbeingReportPolicy';
const NOW = new Date('2026-11-25T12:00:00Z');

describe('consultation inhabituelle', () => {

  test("l'alerte est cochée par défaut et nomme l'auteur", () => {
    expect(WELLBEING_ALERT_EVENTS).toContain('UNUSUAL_ACCESS');
    expect(DEFAULT_ALERT_EVENTS).toContain('UNUSUAL_ACCESS');
    const text = alertText('UNUSUAL_ACCESS', { actorId: '200000000000000001', caseCount: 12 });
    expect(text).toContain('<@200000000000000001>');
    expect(text).toContain('12');
  });
});

describe('historique chaîné', () => {
  const base = { caseId: 'c1', actorId: 'u1', actorName: 'alice', fromValue: null, toValue: null };

  test("l'empreinte dépend de l'entrée et de la précédente", () => {
    const event = { ...base, type: 'CREATED', createdAt: NOW };
    expect(caseEventHash(null, event)).toMatch(/^[0-9a-f]{64}$/);
    expect(caseEventHash('x', event)).not.toBe(caseEventHash(null, event));
    expect(caseEventHash(null, { ...event, type: 'NOTE' })).not.toBe(caseEventHash(null, event));
  });

});

describe('code de suivi du signalement', () => {
  test('un code lisible, sans caractère ambigu', () => {
    const code = generateTrackingCode();
    expect(code).toMatch(/^[A-HJ-NP-Z2-9]{5}-[A-HJ-NP-Z2-9]{5}$/);
    expect(generateTrackingCode()).not.toBe(code);
  });

  test('la saisie est normalisée : casse, espaces et tirets', () => {
    expect(normalizeTrackingCode(' abcde-fgh23 ')).toBe('ABCDEFGH23');
  });

  test("seule l'empreinte est gardée, liée au serveur", () => {
    const hash = trackingCodeHash('g1', 'ABCDE-FGH23');
    expect(hash).not.toContain('ABCDE');
    expect(trackingCodeHash('g1', 'abcde fgh23')).toBe(hash);
    expect(trackingCodeHash('g2', 'ABCDE-FGH23')).not.toBe(hash);
  });

  test('le statut ne dit rien du contenu', () => {
    expect(trackingStatus(null)).toBe('unknown');
    expect(trackingStatus({ status: 'OPEN', assigneeId: null, deletedAt: null })).toBe('received');
    expect(trackingStatus({ status: 'OPEN', assigneeId: 'u1', deletedAt: null })).toBe('in_progress');
    expect(trackingStatus({ status: 'MONITORING', assigneeId: null, deletedAt: null })).toBe('in_progress');
    expect(trackingStatus({ status: 'CLOSED', assigneeId: 'u1', deletedAt: null })).toBe('closed');
    expect(trackingStatus({ status: 'OPEN', assigneeId: null, deletedAt: NOW })).toBe('closed');
  });
});

