import path from 'node:path';
import { afterAll, describe, expect, mock, test } from 'bun:test';
import {
  type Client,
} from 'discord.js';
import { IncomingMessage, ServerResponse } from 'node:http';
import { Socket } from 'node:net';

// Type seul : effacé à la compilation, donc il ne charge pas `api/shared.ts`
// avant que les `mock.module` plus bas n'aient pris effet (les imports statiques
// sont hissés ; la constante `DASHBOARD_ACCESS_ADMIN` est donc importée
// dynamiquement, après les mocks).
import type { AuthClaims, DashboardAccess } from '../../api/shared.js';
import { completeModuleMock } from '../helpers/moduleMock.js';
import { logger } from '../../utils/logger.js';
import { legacyModuleCall, mockDashboardGate, type LegacyModuleContext } from '../helpers/honoDashboard.js';
// Session et garde serveur simulées : la route est servie par Hono.
mockDashboardGate(
  { level: 'admin', canViewDashboard: true, canModerateContent: true, canManageSettings: true, canManageTutoring: true },
  { userId: 'user-1', username: 'Admin' },
);

const GUILD_A = '100000000000000001';

// ═══════════════════════════════════════════════════════════════════════════
// Harnais — la base, le cache, et le panneau tel que Discord le reçoit
// ═══════════════════════════════════════════════════════════════════════════

/** Lignes `TempVoiceModPermissionsConfig`, UNE PAR SERVEUR (`guildId String @id`).
 *  Servir la même ligne à tous les serveurs rendrait T1 et T2 verts sans rien
 *  prouver : c'est exactement la panne qu'ils cherchent. */
const lignesParServeur = new Map<string, Record<string, unknown> | null>();
const configsParServeur = new Map<string, Record<string, unknown> | null>();

/** Ligne `Guild` servie à la route du dashboard (T14, T15). */
let ligneGuild: Record<string, unknown> | null = null;

const prismaMock = {
  tempVoiceModPermissionsConfig: {
    findUnique: mock(async (args: { where: { guildId: string } }) => lignesParServeur.get(args.where.guildId) ?? null),
    upsert: mock(async () => ({})),
  },
  tempVoiceAccessRequestConfig: {
    findUnique: mock(async () => null as Record<string, unknown> | null),
    upsert: mock(async () => ({})),
  },
  tempVoiceChannel: {
    findMany: mock(async () => [] as Array<Record<string, unknown>>),
    findUnique: mock(async () => null as Record<string, unknown> | null),
    create: mock(async () => ({})),
    update: mock(async () => ({})),
    delete: mock(async () => ({})),
  },
  guild: {
    findUnique: mock(async () => ligneGuild),
    update: mock(async () => ({})),
  },
  stickyMessage: { findMany: mock(async () => [] as Array<Record<string, unknown>>) },
  dashboardAuditLog: { create: mock(async () => ({})) },
};

const cheminCache = path.resolve(import.meta.dir, '../../utils/cache.ts');
const mockCache = () => completeModuleMock(cheminCache, {
  getCachedGuild: mock(async (guildId: string) => configsParServeur.get(guildId) ?? null),
  cache: { invalidateGuild: mock(async () => undefined) },
});

for (const relatif of ['../../utils/db']) {
  const fabrique = () => ({ default: prismaMock, prisma: prismaMock, prismaRead: prismaMock, upsertRetryingRace: (upsert: () => Promise<unknown>) => upsert() });
  mock.module(path.resolve(import.meta.dir, `${relatif}.ts`), fabrique);
  mock.module(path.resolve(import.meta.dir, `${relatif}.js`), fabrique);
}
mock.module(cheminCache, mockCache);
mock.module(path.resolve(import.meta.dir, '../../utils/cache.js'), mockCache);

/**
 * ⚠️ CORRECTIF D'ENVIRONNEMENT, PAS UN MOCK — à retirer dès que les liens de
 * `node_modules` de ce worktree sont refaits.
 *
 * MESURÉ dans ce worktree : `node_modules/@kotbo/contracts` est un lien
 * symbolique vers `<autre checkout>/packages/contracts`, et non vers le
 * `packages/contracts` DE CE worktree. Le paquet visé n'exporte pas
 * `RPG_ITEM_RARITIES`, que le code d'ici importe : tout fichier qui charge
 * `api/shared.ts` échoue donc au chargement, sur
 * « Export named 'RPG_ITEM_RARITIES' not found ». C'est antérieur à ce
 * fichier — `channelsManagementRoute.test.ts` échoue à l'identique.
 *
 * Ce `mock.module` ne remplace rien : il redonne au spécificateur
 * `@kotbo/contracts` le VRAI module de ce worktree, celui que `bun` aurait
 * résolu sans le lien croisé. Sans lui, T14 et T15 ne pourraient pas être
 * exécutés du tout.
 */
const contractsDuWorktree = await import(
  path.resolve(import.meta.dir, '../../../../../packages/contracts/src/index.ts')
);
mock.module('@kotbo/contracts', () => contractsDuWorktree);
const { DASHBOARD_ACCESS_ADMIN } = await import('../../api/shared.js');
const { createChannelsManagementRouter } = await import('../../api/routes/dashboard/modules/channels-management.js');
const handleChannelsManagementRoutes = (ctx: LegacyModuleContext & { client: unknown }) =>
  legacyModuleCall(createChannelsManagementRouter(ctx.client as never), ctx);

/**
 * Les avertissements du module, sans `mock.module` sur `../../utils/logger` :
 * `logger` est un objet partagé, on remplace la seule méthode observée et on la
 * rend en fin de fichier. Mocker le module entier ferait disparaître ses autres
 * exports pour les fichiers de test chargés ensuite.
 */
const avertissements: string[] = [];
const warnOriginal = logger.warn;
logger.warn = ((_tag: string, ...args: unknown[]) => {
  avertissements.push(args.map((a) => (a instanceof Error ? a.message : String(a))).join(' '));
}) as typeof logger.warn;
afterAll(() => { logger.warn = warnOriginal; });

/** La ligne que le dashboard écrit : les noms de COLONNES, pas la forme applicative. */
function ligneBase(guildId: string, champs: Record<string, unknown> = {}) {
  return {
    guildId,
    canRename: true,
    canChangeLimit: true,
    canLock: true,
    canChangeWriteMode: true,
    canKickOrBan: true,
    canReserve: true,
    canTransfer: true,
    panelCompactMode: false,
    reservableRoleIds: [] as string[],
    reservationOverflow: 'ASK',
    reservationFallbackChannelId: null,
    panelMode: 'CLASSIC',
    stateLayout: 'GRID3',
    stateColors: 'NEUTRAL',
    panelComponents: 'V2',
    reservationFallbackMode: 'ANY_ROLE',
    ...champs,
  };
}

afterAll(() => { });

// ═══════════════════════════════════════════════════════════════════════════
// T14 & T15 — la route du dashboard
// ═══════════════════════════════════════════════════════════════════════════

describe('T14/T15 — ce que la route accepte et ce qu’elle sert par défaut', () => {
  const GUILD_CONFIG_ROW = {
    autoThreadEnabled: false,
    autoThreadChannels: [],
    autoThreadBotsEnabled: false,
    statsEnabled: false,
    statsConfig: null,
    tempVoiceEnabled: true,
    tempVoiceChannelId: null,
    tempVoiceCategoryId: null,
    tempVoiceNameTemplate: '🔊 Salon de {user}',
    tempVoiceRequiredRoleId: null,
    tempVoiceDefaults: null,
    tempVoiceGenerators: null,
    honeypotEnabled: false,
    honeypotChannelId: null,
    honeypotSanction: 'WARN',
    honeypotReinvite: false,
    wordStatsEnabled: false,
  };

  function requete(body: Record<string, unknown>): IncomingMessage {
    const socket = new Socket();
    const req = new IncomingMessage(socket);
    req.method = 'PATCH';
    req.url = `/api/dashboard/guilds/${GUILD_A}/channels-management`;
    req.headers = { 'content-type': 'application/json' };
    req.push(JSON.stringify(body));
    req.push(null);
    return req;
  }

  interface Reponse extends ServerResponse { body: string }

  function reponse(): Reponse {
    const socket = new Socket();
    const res = new ServerResponse(new IncomingMessage(socket)) as Reponse;
    let code = 200;
    let corps = '';
    Object.defineProperty(res, 'statusCode', { get: () => code, set: (c: number) => { code = c; } });
    res.setHeader = () => res;
    res.getHeader = () => undefined;
    res.writeHead = (c: number) => { code = c; return res; };
    res.end = (chunk?: unknown) => { if (chunk) corps += String(chunk); res.body = corps; return res; };
    return res;
  }

  const clientVide = () => ({
    guilds: {
      cache: new Map<string, unknown>([[GUILD_A, {
        id: GUILD_A,
        name: 'Serveur A',
        preferredLocale: 'en',
        channels: { cache: new Map<string, unknown>() },
        roles: { cache: new Map<string, unknown>() },
        members: { cache: new Map<string, unknown>(), fetch: mock(async () => null) },
      }]]),
    },
  } as unknown as Client);

  async function appeler(method: 'PATCH', body: Record<string, unknown>) {
    ligneGuild = GUILD_CONFIG_ROW;
    const res = reponse();
    await handleChannelsManagementRoutes({
      req: requete(body),
      res,
      parts: ['api', 'dashboard', 'guilds', GUILD_A, 'channels-management'],
      url: new URL(`http://localhost/api/dashboard/guilds/${GUILD_A}/channels-management`),
      client: clientVide(),
      user: { userId: 'user-1', username: 'Admin' } as AuthClaims,
      guildId: GUILD_A,
      access: DASHBOARD_ACCESS_ADMIN as DashboardAccess,
      method,
      auditUser: 'Admin',
      moduleKey: 'channels-management',
    } as never);
    return res;
  }

  const CINQ_CHAMPS = [
    ['panelMode', 'PLEIN_ECRAN'],
    ['stateLayout', 'GRID9'],
    ['stateColors', 'RAINBOW'],
    ['panelComponents', 'V3'],
    ['reservationFallbackMode', 'MEMBRES'],
  ] as const;

  test('T14 — une valeur inconnue est REFUSÉE en 400, champ par champ, et rien n’est écrit', async () => {
    // ÉCHOUE SI : un seul des cinq champs retombe silencieusement sur son
    // défaut côté route. Le rabattre en silence donne le pire des cas : la page
    // annonce « enregistré », la base garde l'ancienne valeur, le panneau ne
    // change pas, et rien ne le signale. Les champs sont invalidés UN PAR UN :
    // les invalider tous ensemble laisserait passer une validation manquante
    // sur quatre d'entre eux.
    const verdicts: Array<{ champ: string; code: number; nomme: boolean; ecritures: number }> = [];
    for (const [champ, valeur] of CINQ_CHAMPS) {
      const avant = (prismaMock.tempVoiceModPermissionsConfig.upsert.mock.calls as unknown[][]).length;
      const res = await appeler('PATCH', {
        tempVoiceModPermissions: { ...ligneBase(GUILD_A), [champ]: valeur },
      });
      const erreur = String(JSON.parse(res.body || '{}').error ?? '');
      verdicts.push({
        champ,
        code: res.statusCode,
        // Le message doit NOMMER le champ ET la valeur refusée : sans ça,
        // l'administrateur voit « 400 » sur un formulaire à onze réglages.
        nomme: erreur.includes(champ) && erreur.includes(valeur),
        ecritures: (prismaMock.tempVoiceModPermissionsConfig.upsert.mock.calls as unknown[][]).length - avant,
      });
    }
    expect(verdicts).toEqual(CINQ_CHAMPS.map(([champ]) => ({ champ, code: 400, nomme: true, ecritures: 0 })));

    // Et le témoin : un corps entièrement valide, lui, passe — sinon le 400
    // ci-dessus pourrait venir de n'importe quoi d'autre dans la requête.
    const ok = await appeler('PATCH', { tempVoiceModPermissions: ligneBase(GUILD_A, { panelMode: 'FLAT' }) });
    expect(ok.statusCode).toBe(200);
  }, 60_000);
});
