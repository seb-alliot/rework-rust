import { describe, expect, test } from 'bun:test';
import {
  bucketSatisfactionDaily,
  clampCommentTimeout,
} from '../../services/features/ticketSatisfactionService.js';

describe('clampCommentTimeout', () => {
  test('borne les valeurs hors plage', () => {
    expect(clampCommentTimeout(5)).toBe(30);
    expect(clampCommentTimeout(99999)).toBe(900);
  });

  test('accepte une valeur valide et arrondit', () => {
    expect(clampCommentTimeout(120)).toBe(120);
    expect(clampCommentTimeout('180')).toBe(180);
    expect(clampCommentTimeout(45.6)).toBe(46);
  });

  test('retombe sur le défaut quand la valeur est inexploitable', () => {
    expect(clampCommentTimeout(undefined)).toBe(120);
    expect(clampCommentTimeout('abc')).toBe(120);
  });
});

describe('bucketSatisfactionDaily', () => {
  const now = new Date('2026-12-10T15:00:00Z');
  const row = (iso: string, rating: number, hasComment = false) => ({ rating, createdAt: new Date(iso), hasComment });

  test('range les notes par jour sur la période et sur celle d\'avant', () => {
    const out = bucketSatisfactionDaily(
      [row('2026-12-10T01:00:00Z', 5, true), row('2026-12-10T20:00:00Z', 3), row('2026-12-04T10:00:00Z', 4), row('2026-12-03T10:00:00Z', 1), row('2026-11-01T10:00:00Z', 5)],
      7,
      now,
    );
    expect(out.current).toHaveLength(7);
    expect(out.previous).toHaveLength(7);
    expect(out.current[6]).toEqual({ date: '2026-12-10', count: 2, average: 4, comments: 1 });
    expect(out.current[0]).toEqual({ date: '2026-12-04', count: 1, average: 4, comments: 0 });
    expect(out.previous[6]).toEqual({ date: '2026-12-03', count: 1, average: 1, comments: 0 });
    expect(out.summary.current).toEqual({ count: 3, average: 4, comments: 1 });
    expect(out.summary.previous.count).toBe(1);
  });

  test('un jour sans note n\'a pas de moyenne', () => {
    const out = bucketSatisfactionDaily([], 7, now);
    expect(out.current.every((d) => d.average === null && d.count === 0)).toBe(true);
    expect(out.summary.current.average).toBeNull();
  });
});
