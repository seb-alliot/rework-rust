import { describe, expect, mock, test } from 'bun:test';
import path from 'node:path';
import type { Guild, } from 'discord.js';

/** La mention neutralisée : un espace de largeur nulle après l'arobase. */
const ZWSP = '\u200b';

const rule = { id: 'rule-1', trigger: 'bonjour', matchType: 'CONTAINS', response: '@here {username} ({tag}) a dit bonjour', responseDestination: 'CHANNEL' };
const mockDb = {
  autoResponse: { findMany: async () => [rule], updateMany: async () => ({ count: 1 }) },
};
for (const file of ['../../utils/db.ts', '../../utils/db.js']) {
  mock.module(path.resolve(import.meta.dir, file), () => ({ default: mockDb, prisma: mockDb, prismaRead: mockDb }));
}

const { resolvePlaceholders } = await import('../../utils/placeholders.js');

describe('gabarits d\'accueil, de départ et de boost', () => {
  test('neutralise @everyone et @here dans le pseudo du membre, pas dans le texte de l\'administrateur', () => {
    const ctx = { guild: {} as Guild, member: { id: '42', displayName: '@everyone gratuit', user: { username: 'salut @here' } } };

    expect(resolvePlaceholders('@everyone accueillez {displayName} ({username})', ctx))
      .toBe(`@everyone accueillez @${ZWSP}everyone gratuit (salut @${ZWSP}here)`);
    expect(resolvePlaceholders('{nom} / {pseudo}', ctx)).toBe(`@${ZWSP}everyone gratuit / salut @${ZWSP}here`);
  });
});
