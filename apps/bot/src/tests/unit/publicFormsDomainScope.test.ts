import { beforeEach, describe, expect, mock, test } from 'bun:test';
import path from 'node:path';
import type { Client } from 'discord.js';

const OWN = '123456789012345678';
const OTHER = '223456789012345678';

type Data = Record<string, unknown>;
const customForm = (guildId: string): Data => ({
  id: 'form1', name: 'F', description: null, structure: { fields: [] }, guildId,
  isRecruitment: false, requiresDiscordAuth: false, theme: null, customCss: null, isActive: true,
});
const mockDb = {
  recruitmentForm: { findFirst: mock(async (): Promise<Data | null> => null) },
  customForm: { findFirst: mock(async (): Promise<Data | null> => null) },
};
for (const ext of ['ts', 'js']) {
  mock.module(path.resolve(import.meta.dir, `../../utils/db.${ext}`), () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb }));
}

const { createPublicFormsRouter } = await import('../../api/hono/routes/public/publicForms.js');
const { customDomainScope } = await import('../../services/system/customDomain.js');

const router = createPublicFormsRouter({} as unknown as Client);
const scoped = <T>(guildIds: string[], fn: () => T) => customDomainScope.run(guildIds, fn);

beforeEach(() => {
  mockDb.recruitmentForm.findFirst.mockImplementation(async () => null);
  mockDb.customForm.findFirst.mockImplementation(async () => customForm(OTHER));
});

describe('formulaires publics sur domaine perso', () => {

  test("refuse l'envoi vers le formulaire d'un autre serveur", async () => {
    const res = await scoped([OWN], () => router.request('/api/public/custom-forms/form1/submit', {
      method: 'POST', headers: { 'content-type': 'application/json', 'x-forwarded-for': '10.9.9.1' }, body: '{"data":{}}',
    }));
    expect(res.status).toBe(404);
  });
});
