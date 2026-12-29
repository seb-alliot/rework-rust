import { describe, expect, mock, test } from 'bun:test';

let row: Record<string, unknown> | null = null;

mock.module('../../utils/db.js', () => {
  const db = { aegisConfig: { findUnique: async () => row } };
  return { default: db, prisma: db, prismaRead: db };
});

mock.module('../../utils/cache.js', () => ({
  cache: {
    wrap: async (_k: string, _ttl: number, fn: () => Promise<unknown>) => fn(),
    delete: async () => {},
  },
}));

let plan = 'PRO';
mock.module('../../services/system/planService.js', () => ({ getGuildPlan: async () => plan }));

const { getAegisConfig, getAegisSendConfig } = await import('../../services/moderation/aegis/aegisConfig');


describe('getAegisConfig / getAegisSendConfig', () => {
  test('module éteint sans consentement : rien ne part', async () => {
    row = { guildId: '1', enabled: false, trainingConsent: false };
    expect(await getAegisConfig('1')).toBeNull();
    expect(await getAegisSendConfig('1')).toBeNull();
  });

  test('module éteint mais partage accepté : envoi seul autorisé', async () => {
    row = { guildId: '1', enabled: false, trainingConsent: true };
    expect(await getAegisConfig('1')).toBeNull();
    expect(await getAegisSendConfig('1')).toMatchObject({ guildId: '1', enabled: false, trainingConsent: true });
  });

  test('module allumé : actif dans les deux cas', async () => {
    row = { guildId: '1', enabled: true, trainingConsent: false };
    expect(await getAegisConfig('1')).toMatchObject({ guildId: '1', enabled: true });
    expect(await getAegisSendConfig('1')).toMatchObject({ guildId: '1', enabled: true });
  });

  test('offre gratuite : revue seule, sans modules derives ni analyse etendue', async () => {
    plan = 'FREE';
    row = {
      guildId: '1', enabled: true, trainingConsent: false, analyzeEdits: true,
      conflictEnabled: true, harassmentEnabled: true, distressEnabled: true,
      analyzeThreads: true, analyzeVoiceChats: true, analyzeNicknames: true, analyzeTickets: true, ticketPriorityBoost: true,
    };
    expect(await getAegisConfig('1')).toMatchObject({
      enabled: true, reviewOnly: true, analyzeEdits: true,
      conflictEnabled: false, harassmentEnabled: false, distressEnabled: false,
      analyzeThreads: false, analyzeVoiceChats: false, analyzeNicknames: false, analyzeTickets: false, ticketPriorityBoost: false,
    });

    row = { guildId: '1', enabled: false, trainingConsent: false };
    expect(await getAegisConfig('1')).toBeNull();
    plan = 'PRO';
    row = { guildId: '1', enabled: true, trainingConsent: false };
    expect((await getAegisConfig('1'))?.reviewOnly).toBeUndefined();
  });
});
