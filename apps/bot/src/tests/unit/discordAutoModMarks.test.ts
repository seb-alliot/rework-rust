import { describe, expect, mock, test } from 'bun:test';

mock.module('../../services/moderation/sanctionService.js', () => ({
  getAutomodWarnWeight: async () => 1,
  registerBanSanction: async () => {},
  registerJailSanction: async () => {},
  registerKickSanction: async () => {},
  registerSoftbanSanction: async () => {},
  registerTimeoutSanction: async () => {},
  registerWarnSanction: async () => {},
}));
mock.module('../../services/moderation/jailService.js', () => ({ isJailConfigured: async () => true }));
const { applyAutoSanction } = await import('../../services/moderation/autoSanction.js');

describe('applyAutoSanction', () => {
  const params = (action: 'WARN' | 'TIMEOUT' | 'BAN') => ({
    client: { user: { id: 'bot', tag: 'bot#0' } } as never,
    guild: { id: `g` } as never,
    user: { id: 'u', tag: 'u#0' } as never,
    member: null,
    action,
    durationMin: null,
    reason: 'test',
  });

  test('sans marque, chemin normal (warn appliqué)', async () => {
    expect(await applyAutoSanction({ ...params('WARN'), user: { id: 'fresh', tag: 'f#0' } as never })).toEqual({ applied: 'WARN', done: true });
  });
});
