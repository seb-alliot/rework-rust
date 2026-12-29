import { describe, expect, test } from 'bun:test';
import { alertText } from '../../services/staff/wellbeingAlertPolicy';
import {
  isBreakGlassActive,
} from '../../services/staff/wellbeingAccessPolicy';
import { staleCutoff } from '../../services/staff/wellbeingCasePolicy';
import {
  REPORT_COOLDOWN_MS,
  cleanResources,
  resourcesMessage,
  shouldAcceptReport,
} from '../../services/staff/wellbeingReportPolicy';

describe("accès d'urgence à deux clés", () => {
  const now = new Date('2026-11-24T12:00:00Z');
  const later = new Date('2026-11-24T14:00:00Z');

  test("seul un accès validé et non échu ouvre les dossiers", () => {
    expect(isBreakGlassActive({ status: 'APPROVED', expiresAt: later }, now)).toBe(true);
    expect(isBreakGlassActive({ status: 'PENDING', expiresAt: later }, now)).toBe(false);
    expect(isBreakGlassActive({ status: 'APPROVED', expiresAt: now }, now)).toBe(false);
  });

  test("une demande en attente le dit dans l'alerte", () => {
    expect(alertText('BREAK_GLASS', { actorId: '1', stage: 'requested', reason: 'Enquête' })).toContain('à valider');
  });
});

describe("ressources d'aide", () => {
  test('seuls les liens web sûrs sont gardés, et les champs sont bornés', () => {
    const cleaned = cleanResources([
      { label: 'Écoute', phone: '3114', url: 'https://example.org' },
      { label: 'Piège', url: 'javascript:alert(1)' },
      { label: '', url: 'https://vide.org' },
      'pas un objet',
    ]);
    expect(cleaned).toEqual([
      { label: 'Écoute', phone: '3114', url: 'https://example.org', description: null, locale: null },
      { label: 'Piège', phone: null, url: null, description: null, locale: null },
    ]);
  });

  test('au plus dix ressources', () => {
    expect(cleanResources(Array.from({ length: 15 }, (_, i) => ({ label: `R${i}` })))).toHaveLength(10);
  });

  test('le message liste les ressources sans rien dire du dossier', () => {
    const text = resourcesMessage('Mon serveur', [{ label: 'Écoute', phone: '3114', url: null, description: 'Jour et nuit', locale: null }]);
    expect(text).toContain('Mon serveur');
    expect(text).toContain('Écoute');
    expect(text).toContain('3114');
  });
});

describe('relances et signalements', () => {
  test("un dossier critique est relancé passé le délai d'inactivité", () => {
    const now = new Date('2026-11-24T00:00:00Z');
    expect(staleCutoff(now, 7).toISOString()).toBe('2026-11-17T00:00:00.000Z');
  });

  test('un membre ne peut envoyer qu un signalement par période', () => {
    const now = 1_000_000_000;
    expect(shouldAcceptReport(undefined, now)).toBe(true);
    expect(shouldAcceptReport(now - 1_000, now)).toBe(false);
    expect(shouldAcceptReport(now - REPORT_COOLDOWN_MS, now)).toBe(true);
  });

  test("un signalement anonyme ne nomme personne dans l'alerte", () => {
    const text = alertText('REPORT', { actorId: '200000000000000001', anonymous: true });
    expect(text).not.toContain('200000000000000001');
  });

  test("la relance d'un dossier ne dit rien de son contenu", () => {
    expect(alertText('REMINDER', { actorId: '', reminder: 'review' })).toContain('suivi');
    expect(alertText('REMINDER', { actorId: '', reminder: 'stale', days: 7 })).toContain('7');
  });
});

