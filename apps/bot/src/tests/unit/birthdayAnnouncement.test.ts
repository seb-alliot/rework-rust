/**
 * Annonce des anniversaires : choix du message, liste des membres fêtés,
 * heure d'envoi et courbe des inscriptions. Rien ici ne
 * touche à la base ni à Discord.
 */
import { describe, expect, test } from 'bun:test';
import {
  joinMentions,
  signupsByMonth,
} from '../../services/features/birthdayAnnouncement';
import { localHourIn } from '../../services/features/birthdayCalendar';

describe('joinMentions', () => {
  test('cite un seul membre tel quel', () => {
    expect(joinMentions(['1'], 'fr')).toBe('<@1>');
  });

  test('relie plusieurs membres dans la langue du serveur', () => {
    expect(joinMentions(['1', '2', '3'], 'fr')).toBe('<@1>, <@2> et <@3>');
    expect(joinMentions(['1', '2'], 'en')).toBe('<@1> and <@2>');
  });
});

describe('localHourIn', () => {
  test('lit l\'heure dans le fuseau du serveur', () => {
    const instant = new Date('2026-07-14T07:30:00Z');
    expect(localHourIn(instant, 'UTC')).toBe(7);
    expect(localHourIn(instant, 'Europe/Paris')).toBe(9);
    expect(localHourIn(new Date('2026-07-14T22:30:00Z'), 'Europe/Paris')).toBe(0);
  });
});

describe('signupsByMonth', () => {
  test('compte les inscriptions des derniers mois, mois vides compris', () => {
    const now = new Date('2026-11-15T12:00:00Z');
    const dates = [
      new Date('2026-11-02T10:00:00Z'),
      new Date('2026-11-10T10:00:00Z'),
      new Date('2026-09-30T10:00:00Z'),
      new Date('2026-01-01T10:00:00Z'),
    ];
    expect(signupsByMonth(dates, now, 3)).toEqual([
      { month: '2026-09', count: 1 },
      { month: '2026-10', count: 0 },
      { month: '2026-11', count: 2 },
    ]);
  });

  test('remonte sur l\'année précédente', () => {
    const now = new Date('2026-01-15T12:00:00Z');
    expect(signupsByMonth([new Date('2025-12-24T10:00:00Z')], now, 2)).toEqual([
      { month: '2025-12', count: 1 },
      { month: '2026-01', count: 0 },
    ]);
  });
});
