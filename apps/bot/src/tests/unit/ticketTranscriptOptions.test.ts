import { describe, expect, it } from 'bun:test';
import { withClosedSpan } from '../../services/features/ticketTranscriptOptions.js';
const ticket = {
  closedAt: new Date('2027-01-10T12:00:00Z'),
  closedSpans: [{ from: '2027-01-03T00:00:00Z', to: '2027-01-04T00:00:00Z' }],
};

describe('withClosedSpan', () => {
  it('ajoute la période qui s\'achève', () => {
    const spans = withClosedSpan(ticket) as { from: string; to: string }[];
    expect(spans).toHaveLength(2);
    expect(spans[1].from).toBe('2027-01-10T12:00:00.000Z');
  });

  it('ne change rien sans fermeture', () => {
    expect(withClosedSpan({ closedAt: null, closedSpans: ticket.closedSpans })).toEqual(ticket.closedSpans);
  });
});
