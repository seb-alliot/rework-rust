import { describe, expect, test } from 'bun:test';
import {
  DEFAULT_ALERT_EVENTS,
  WELLBEING_ALERT_EVENTS,
  alertText,
} from '../../services/staff/wellbeingAlertPolicy';
import {
  DISSOLUTION_DELAY_HOURS,
  dissolutionDate,
  dissolutionDue,
  emptiesComposition,
} from '../../services/staff/wellbeingAccessPolicy';
import { REPORTER_REPLY_MAX } from '../../services/staff/wellbeingReportPolicy';

const HOUR = 3_600_000;
const NOW = new Date('2026-11-25T12:00:00Z');

describe('dissolution différée de la cellule', () => {
  test('prend effet 24 heures après la demande', () => {
    expect(DISSOLUTION_DELAY_HOURS).toBe(24);
    expect(dissolutionDate(NOW).getTime() - NOW.getTime()).toBe(24 * HOUR);
  });

  test("n'est appliquée qu'une fois l'échéance passée", () => {
    expect(dissolutionDue(null, NOW)).toBe(false);
    expect(dissolutionDue(new Date(NOW.getTime() + HOUR), NOW)).toBe(false);
    expect(dissolutionDue(new Date(NOW.getTime() - 1), NOW)).toBe(true);
  });

  test('vider toute la cellule revient à la dissoudre', () => {
    expect(emptiesComposition({ teamUserIds: [], teamRoleIds: [] })).toBe(true);
    expect(emptiesComposition({ teamUserIds: ['u1'], teamRoleIds: [] })).toBe(false);
    expect(emptiesComposition({ teamUserIds: [], teamRoleIds: ['r1'] })).toBe(false);
  });

  test("chaque étape est annoncée, l'alerte est cochée par défaut", () => {
    expect(WELLBEING_ALERT_EVENTS).toContain('DISSOLUTION');
    expect(DEFAULT_ALERT_EVENTS).toContain('DISSOLUTION');
    const until = new Date(NOW.getTime() + 24 * HOUR);
    const requested = alertText('DISSOLUTION', { actorId: '200000000000000001', stage: 'dissolution_requested', expiresAt: until });
    expect(requested).toContain('<@200000000000000001>');
    expect(requested).toContain(`<t:${Math.floor(until.getTime() / 1000)}:R>`);
    expect(alertText('DISSOLUTION', { actorId: '1', stage: 'dissolution_cancelled' })).not.toBe(requested);
    expect(alertText('DISSOLUTION', { actorId: '', stage: 'dissolution_applied' })).not.toBe(requested);
  });
});

describe('réponse au signaleur', () => {
  test('un message court', () => {
    expect(REPORTER_REPLY_MAX).toBe(500);
  });
});
