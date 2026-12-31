import { describe, expect, test } from 'bun:test';
import { parseReminderRepeat } from '../../services/staff/reminderRepeat.js';

describe('parseReminderRepeat', () => {
  test('ne laisse passer que les répétitions connues', () => {
    expect(parseReminderRepeat('weekly')).toBe('weekly');
    expect(parseReminderRepeat('hourly')).toBeNull();
    expect(parseReminderRepeat(null)).toBeNull();
  });
});
