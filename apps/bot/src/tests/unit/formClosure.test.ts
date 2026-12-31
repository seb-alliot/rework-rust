import { expect, test } from 'bun:test';
import { decideFormAvailability } from '../../services/staff/recruitmentFormAvailability.js';

test('les plafonds de recrutement ne rouvrent pas un formulaire fermé par sa date', () => {
  const closed = { isActive: false, autoClosedReason: 'DATE' };
  expect(decideFormAvailability({ ...closed, pending: 0, accepted: 0, maxPending: 3, maxAccepted: null })).toEqual(closed);
});
