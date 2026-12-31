import { describe, expect, test } from 'bun:test';
import {
  beginTicketOpening,
  endTicketOpening,
} from '../../services/features/ticketRecordingNotice.js';

describe("avertissement d'enregistrement", () => {

  test('un second clic pendant la lecture est refusé', () => {
    expect(beginTicketOpening('g', 'u')).toBe(true);
    expect(beginTicketOpening('g', 'u')).toBe(false);
    expect(beginTicketOpening('g', 'autre')).toBe(true);
    endTicketOpening('g', 'u');
    endTicketOpening('g', 'autre');
    expect(beginTicketOpening('g', 'u')).toBe(true);
    endTicketOpening('g', 'u');
  });
});
