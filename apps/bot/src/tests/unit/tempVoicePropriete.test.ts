import { afterEach, beforeEach, describe, expect, jest, mock, test } from 'bun:test';
import { IncomingMessage, ServerResponse } from 'node:http';
import { Socket } from 'node:net';
import path from 'node:path';
import { type Client } from 'discord.js';
import { completeModuleMock } from '../helpers/moduleMock.js';
import { DASHBOARD_ACCESS_ADMIN, type AuthClaims, type DashboardAccess } from '../../api/shared.js';
import { legacyModuleCall, mockDashboardGate, type LegacyModuleContext } from '../helpers/honoDashboard.js';
// Session et garde serveur simulées : la route est servie par Hono.
mockDashboardGate(
  { level: 'admin', canViewDashboard: true, canModerateContent: true, canManageSettings: true, canManageTutoring: true },
  { userId: 'user-1', username: 'Admin' },
);

/**
 * Passation d'un salon temporaire dont le propriétaire part.
 *
 * Tout passe par les vrais écouteurs (`VoiceStateUpdate`, `InteractionCreate`)
 * et, pour le dashboard, par le vrai gestionnaire PATCH/GET : seuls Discord,
 * Prisma, le cache et l'envoi des logs sont simulés. Le temps est simulé
 * (`jest.useFakeTimers`) : les délais se font avancer, jamais attendre.
 */

// ─── Base simulée : une seule ligne de réglages, écrite par la route, lue par le bot ───
let ligne: Record<string, unknown> | null = null;
const prismaMock = {
  tempVoiceModPermissionsConfig: {
    findUnique: mock(async () => ligne),
    upsert: mock(async (args: { create: Record<string, unknown>; update: Record<string, unknown> }) => {
      ligne = ligne ? { ...ligne, ...args.update } : { ...args.create };
      return ligne;
    }),
  },
  tempVoiceAccessRequestConfig: { findUnique: mock(async () => null), upsert: mock(async () => ({})) },
  tempVoiceChannel: {
    findMany: mock(async () => [] as Array<Record<string, unknown>>),
    findUnique: mock(async () => null),
    create: mock(async () => ({})),
    update: mock(async () => ({})),
    delete: mock(async () => ({})),
  },
  guild: { findUnique: mock(async () => ({ id: GUILD, tempVoiceEnabled: true })), update: mock(async () => ({})) },
  dashboardAuditLog: { create: mock(async () => ({})) },
};

const MODO_ROLE = '900000000000000001';
let guildConfig: Record<string, unknown> = {};
const envoyerLog = mock(async (..._args: unknown[]) => undefined);

const cachePath = path.resolve(import.meta.dir, '../../utils/cache.ts');
const moduleMocks: Array<[string, () => Record<string, unknown>]> = [
  ['../../utils/db', () => ({ default: prismaMock, prisma: prismaMock, prismaRead: prismaMock })],
  ['../../utils/cache', () => completeModuleMock(cachePath, {
    getCachedGuild: mock(async () => guildConfig),
    cache: { invalidateGuild: mock(async () => undefined) },
  })],
  ['../../utils/logDispatch', () => ({ sendLogEmbed: envoyerLog })],
];
for (const [relatif, fabrique] of moduleMocks) {
  mock.module(path.resolve(import.meta.dir, `${relatif}.ts`), fabrique);
  mock.module(path.resolve(import.meta.dir, `${relatif}.js`), fabrique);
}
const { createChannelsManagementRouter, normalizeTempVoiceModPermissionsInput } = await import('../../api/routes/dashboard/modules/channels-management.js');
const handleChannelsManagementRoutes = (ctx: LegacyModuleContext & { client: unknown }) =>
  legacyModuleCall(createChannelsManagementRouter(ctx.client as never), ctx);

const GUILD = '100000000000000000';

beforeEach(() => {
  jest.useFakeTimers();
  ligne = null;
  guildConfig = { tempVoiceEnabled: true, moderatorRoleId: MODO_ROLE, language: 'fr' };
  envoyerLog.mockClear();
  prismaMock.tempVoiceChannel.delete.mockClear();
});

afterEach(() => {
  jest.useRealTimers();
});

// ─── Dashboard : normaliseur, GET/PATCH, et le bot qui suit sans redémarrer ───

function requete(methode: string, corps: Record<string, unknown>): IncomingMessage {
  const req = new IncomingMessage(new Socket());
  req.method = methode;
  req.url = `/api/dashboard/guilds/${GUILD}/channels-management`;
  req.headers = { 'content-type': 'application/json' };
  req.push(JSON.stringify(corps));
  req.push(null);
  return req;
}

async function route(methode: 'GET' | 'PATCH', corps: Record<string, unknown> = {}) {
  const res = new ServerResponse(new IncomingMessage(new Socket())) as ServerResponse & { corps: string };
  let statut = 200;
  res.corps = '';
  Object.defineProperty(res, 'statusCode', { get: () => statut, set: (c: number) => { statut = c; } });
  res.setHeader = () => res;
  res.writeHead = (c: number) => { statut = c; return res; };
  res.end = ((morceau?: unknown) => { if (morceau) res.corps += String(morceau); return res; }) as never;
  await handleChannelsManagementRoutes({
    req: requete(methode, corps),
    res,
    parts: ['api', 'dashboard', 'guilds', GUILD, 'channels-management'],
    url: new URL(`http://localhost/api/dashboard/guilds/${GUILD}/channels-management`),
    client: {
      guilds: {
        cache: new Map([[GUILD, {
          id: GUILD, name: 'Serveur', preferredLocale: 'fr',
          channels: { cache: new Map() }, roles: { cache: new Map() },
          members: { cache: new Map(), fetch: mock(async () => null) },
        }]]),
      },
    } as unknown as Client,
    user: { userId: 'u', username: 'Admin' } as AuthClaims,
    guildId: GUILD,
    access: DASHBOARD_ACCESS_ADMIN as DashboardAccess,
    method: methode,
    auditUser: 'Admin',
    moduleKey: 'channels-management',
  } as never);
  return { statut, corps: res.corps ? JSON.parse(res.corps) as Record<string, unknown> : {} };
}

describe('dashboard : les six réglages de passation', () => {
  test('normaliseur : valeurs valides, limites et invalides', () => {
    expect(normalizeTempVoiceModPermissionsInput({
      handoverDmEnabled: false, handoverDelaySeconds: 10, claimEmbedEnabled: false,
      claimWho: 'moderators', moderatorClaimOverride: false, deleteWhenEmpty: false,
    })).toEqual({ data: {
      handoverDmEnabled: false, handoverDelaySeconds: 10, claimEmbedEnabled: false,
      claimWho: 'moderators', moderatorClaimOverride: false, deleteWhenEmpty: false,
    } });
    expect(normalizeTempVoiceModPermissionsInput({ handoverDelaySeconds: 300 })).toEqual({ data: { handoverDelaySeconds: 300 } });
    for (const invalide of [9, 301, 30.5, '30', null]) {
      const r = normalizeTempVoiceModPermissionsInput({ handoverDelaySeconds: invalide }) as { error?: string };
      expect(r.error).toContain('Délai de passation (handoverDelaySeconds)');
      expect(r.error).toContain('de 10 à 300');
      expect(r.error).toContain("Rien n'a été enregistré");
    }
    expect((normalizeTempVoiceModPermissionsInput({ claimWho: 'tous' }) as { error?: string }).error)
      .toContain('Qui peut récupérer le salon (claimWho) : « tous »');
    // Booléens : tout ce qui n'est pas `true` vaut `false`, comme les interrupteurs voisins.
    expect(normalizeTempVoiceModPermissionsInput({ deleteWhenEmpty: 'oui' })).toEqual({ data: { deleteWhenEmpty: false } });
  });

  test('PATCH invalide : 400 en français, rien n\'est écrit', async () => {
    prismaMock.tempVoiceModPermissionsConfig.upsert.mockClear();
    const r = await route('PATCH', { tempVoiceModPermissions: { handoverDelaySeconds: 5 } });
    expect(r.statut).toBe(400);
    expect(String(r.corps.error)).toContain('de 10 à 300');
    expect(prismaMock.tempVoiceModPermissionsConfig.upsert).not.toHaveBeenCalled();
  });
});
