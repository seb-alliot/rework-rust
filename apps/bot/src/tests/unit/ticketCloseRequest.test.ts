import { describe, expect, it } from 'bun:test';
import {
  clampCloseRequestHours,
  PAUSE_DURATIONS,
} from '../../services/features/ticketCloseRequestService.js';

describe('pause d\'un ticket', () => {

  it('« indefinite » est la seule durée sans échéance', () => {
    expect(Object.entries(PAUSE_DURATIONS).filter(([, ms]) => ms === null).map(([k]) => k)).toEqual(['indefinite']);
  });
});

describe('demande de fermeture', () => {

  it('borne le délai entre 1 et 168 heures', () => {
    expect(clampCloseRequestHours(0)).toBeNull();
    expect(clampCloseRequestHours('abc')).toBeNull();
    expect(clampCloseRequestHours(500)).toBe(168);
    expect(clampCloseRequestHours(24.9)).toBe(24);
  });
});
