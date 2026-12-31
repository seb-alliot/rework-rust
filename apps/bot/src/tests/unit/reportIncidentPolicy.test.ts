import { describe, expect, test } from 'bun:test';
import { cleanReason, reporterAbuseVerdict } from '../../services/moderation/reportIncidentPolicy.js';

describe('mauvais signalants', () => {
  test('rien sous le seuil ou protection coupée', () => {
    expect(reporterAbuseVerdict('BLOCK', 3, 2).act).toBe(false);
    expect(reporterAbuseVerdict('OFF', 3, 3).act).toBe(false);
  });

  test('agit au seuil puis à chaque multiple, pas entre les deux', () => {
    expect(reporterAbuseVerdict('WARN', 3, 3)).toEqual({ act: true, block: false, sanction: 'WARN' });
    expect(reporterAbuseVerdict('WARN', 3, 4).act).toBe(false);
    expect(reporterAbuseVerdict('WARN', 3, 6).act).toBe(true);
  });

  test('chaque mode donne son effet', () => {
    expect(reporterAbuseVerdict('FLAG', 2, 2)).toEqual({ act: true, block: false, sanction: null });
    expect(reporterAbuseVerdict('BLOCK', 2, 2)).toEqual({ act: true, block: true, sanction: null });
    expect(reporterAbuseVerdict('TIMEOUT', 2, 2).sanction).toBe('TIMEOUT');
  });

  test('un seuil invalide vaut 1', () => {
    expect(reporterAbuseVerdict('FLAG', 0, 1).act).toBe(true);
  });
});

test('la raison est resserrée et bornée', () => {
  expect(cleanReason('  a \n\n b  ')).toBe('a b');
  expect(cleanReason('x'.repeat(2000)).length).toBe(1000);
});
