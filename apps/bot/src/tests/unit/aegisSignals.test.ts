import { describe, expect, test } from 'bun:test';
import {
  decideToxicity,
} from '../../services/moderation/aegis/aegisSignals';

const thresholds = { reviewThreshold: 80, autoThreshold: 95 };

describe('decideToxicity', () => {
  test('trois zones', () => {
    expect(decideToxicity(0.6825, thresholds, false)).toBe('none');
    expect(decideToxicity(0.8966, thresholds, false)).toBe('review');
    expect(decideToxicity(0.959, thresholds, false)).toBe('auto');
  });

  test('une note en retard ne supprime plus, elle part en revue', () => {
    expect(decideToxicity(0.99, thresholds, true)).toBe('review');
  });

  test("un membre exempté est noté, mais jamais sanctionné d'office", () => {
    expect(decideToxicity(0.99, thresholds, false, true)).toBe('review');
    expect(decideToxicity(0.85, thresholds, false, true)).toBe('review');
    expect(decideToxicity(0.1, thresholds, false, true)).toBe('none');
  });
});
