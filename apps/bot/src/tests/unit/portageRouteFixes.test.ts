import { describe, expect, test } from 'bun:test';
import { validateScenario } from '@kotbo/shared';

describe('correctifs relevés par le portage', () => {

  test('des points ou un délai illisibles sont refusés', () => {
    const step = { id: 's', content: 'x', authorName: 'y', points: Number.NaN, delaySeconds: Number.NaN };
    const codes = validateScenario({ title: 't', steps: [step as never] }).map((issue) => issue.code);
    expect(codes).toContain('BAD_POINTS');
    expect(codes).toContain('BAD_DELAY');
  });
});
