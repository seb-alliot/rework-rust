import { IncomingMessage, ServerResponse } from 'node:http';
import { Socket } from 'node:net';
import path from 'node:path';
import { afterAll, describe, expect, mock, test } from 'bun:test';
import { type Client } from 'discord.js';

import type { AuthClaims, DashboardAccess } from '../../api/shared.js';
import { completeModuleMock } from '../helpers/moduleMock.js';
import { logger } from '../../utils/logger.js';
import { legacyModuleCall, mockDashboardGate, type LegacyModuleContext } from '../helpers/honoDashboard.js';
// Session et garde serveur simulées : la route est servie par Hono.
mockDashboardGate(
  { level: 'admin', canViewDashboard: true, canModerateContent: true, canManageSettings: true, canManageTutoring: true },
  { userId: 'user-1', username: 'Admin' },
);

const GUILD = '120000000000000000';
const GEN_V1 = '510000000000000002';
const GEN_V2 = '510000000000000003';

// ═══════════════════════════════════════════════════════════════════════════
// Mocks de modules — posés AVANT l'import de l'écouteur et de la route
// ═══════════════════════════════════════════════════════════════════════════

/** Lignes `TempVoiceModPermissionsConfig`, UNE PAR SERVEUR (`guildId String @id`).
 *  Servir la même ligne à tout le monde rendrait les tests de portée verts sans
 *  rien prouver. */
const lignesParServeur = new Map<string, Record<string, unknown> | null>();
/** Configuration `Guild` servie par le cache, une par serveur : c'est elle qui
 *  porte `tempVoiceGenerators`, donc les surcharges. */
const configsParServeur = new Map<string, Record<string, unknown> | null>();
/** Tout ce qui a été écrit dans `TempVoiceChannel` : c'est là qu'on lit si
 *  `generatorChannelId` a bien été posé à la création. */
const salonsEnregistres: Array<Record<string, unknown>> = [];

const prismaMock = {
  tempVoiceModPermissionsConfig: {
    findUnique: mock(async (args: { where: { guildId: string } }) =>
      lignesParServeur.get(args.where.guildId) ?? null),
    upsert: mock(async () => ({})),
  },
  tempVoiceAccessRequestConfig: {
    findUnique: mock(async () => null as Record<string, unknown> | null),
    upsert: mock(async () => ({})),
  },
  tempVoiceChannel: {
    findMany: mock(async () => [] as Array<Record<string, unknown>>),
    findUnique: mock(async () => null as Record<string, unknown> | null),
    create: mock(async (args: { data: Record<string, unknown> }) => {
      salonsEnregistres.push(args.data);
      return args.data;
    }),
    update: mock(async () => ({})),
    delete: mock(async () => ({})),
  },
  // La route de sauvegarde lit et écrit `Guild`, et journalise.
  guild: {
    findUnique: mock(async () => null as Record<string, unknown> | null),
    update: mock(async () => ({})),
  },
  dashboardAuditLog: { create: mock(async () => ({})) },
  dashboardFeatureConfig: { upsert: mock(async () => ({})) },
};

const cheminCache = path.resolve(import.meta.dir, '../../utils/cache.ts');
const mockCache = () => completeModuleMock(cheminCache, {
  getCachedGuild: mock(async (guildId: string) => configsParServeur.get(guildId) ?? null),
  cache: { invalidateGuild: mock(async () => undefined) },
});

const mocksModules: Array<[string, () => Record<string, unknown>]> = [
  ['../../utils/db', () => ({ default: prismaMock, prisma: prismaMock, prismaRead: prismaMock, upsertRetryingRace: (upsert: () => Promise<unknown>) => upsert() })],
  ['../../utils/cache', mockCache],
];

for (const [relatif, fabrique] of mocksModules) {
  mock.module(path.resolve(import.meta.dir, `${relatif}.ts`), fabrique);
  mock.module(path.resolve(import.meta.dir, `${relatif}.js`), fabrique);
}

/**
 * ⚠️ CORRECTIF D'ENVIRONNEMENT, PAS UN MOCK — à retirer dès que les liens de
 * `node_modules` de ce worktree sont refaits. Même remède que
 * `tempVoicePanelParite.test.ts`, pour la même cause.
 *
 * MESURÉ ici : `node_modules/@kotbo/contracts` est un lien symbolique vers le
 * `packages/contracts` d'un AUTRE checkout, qui n'exporte pas
 * `RPG_ITEM_RARITIES` — que le code d'ici importe. Tout fichier qui charge
 * `api/shared.ts` échoue donc au chargement, `channelsManagementRoute.test.ts`
 * compris (antérieur à ce fichier, et cassé à l'identique).
 *
 * Ce `mock.module` ne remplace rien : il redonne au spécificateur
 * `@kotbo/contracts` le VRAI module de ce worktree, celui que `bun` aurait
 * résolu sans le lien croisé. Sans lui, AUCUN des quinze tests ne pourrait être
 * exécuté : l'échec est au chargement du fichier.
 */
const contractsDuWorktree = await import(
  path.resolve(import.meta.dir, '../../../../../packages/contracts/src/index.ts')
);
mock.module('@kotbo/contracts', () => contractsDuWorktree);
const { DASHBOARD_ACCESS_ADMIN } = await import('../../api/shared.js');
const { createChannelsManagementRouter, normalizeTempVoiceModPermissionsInput } = await import('../../api/routes/dashboard/modules/channels-management.js');
const handleChannelsManagementRoutes = (ctx: LegacyModuleContext & { client: unknown }) =>
  legacyModuleCall(createChannelsManagementRouter(ctx.client as never), ctx);

/**
 * Les avertissements du module, sans `mock.module` sur `../../utils/logger`.
 *
 * `logger` est un objet partagé : on remplace la seule méthode qu'on observe et
 * on la rend en fin de fichier. Mocker le module entier ferait disparaître ses
 * autres exports pour les fichiers de test chargés ensuite.
 */
const avertissements: string[] = [];
const warnOriginal = logger.warn;
logger.warn = ((_tag: string, ...args: unknown[]) => {
  avertissements.push(args.map((a) => (a instanceof Error ? a.message : String(a))).join(' '));
}) as typeof logger.warn;
afterAll(() => { logger.warn = warnOriginal; });

// ═══════════════════════════════════════════════════════════════════════════
// Harnais : la route de sauvegarde du dashboard
// ═══════════════════════════════════════════════════════════════════════════

function requeteRoute(body: Record<string, unknown>): IncomingMessage {
  const socket = new Socket();
  const req = new IncomingMessage(socket);
  req.method = 'PATCH';
  req.url = `/api/dashboard/guilds/${GUILD}/channels-management`;
  req.headers = { 'content-type': 'application/json' };
  req.push(JSON.stringify(body));
  req.push(null);
  return req;
}

interface ReponseRoute extends ServerResponse { body: string }

function reponseRoute(): ReponseRoute {
  const socket = new Socket();
  const res = new ServerResponse(new IncomingMessage(socket)) as ReponseRoute;
  let code = 200;
  let corps = '';
  Object.defineProperty(res, 'statusCode', { get: () => code, set: (v: number) => { code = v; } });
  res.setHeader = () => res;
  res.getHeader = () => undefined;
  res.writeHead = (statusCode: number) => { code = statusCode; return res; };
  res.end = (chunk?: unknown) => {
    if (chunk) corps += String(chunk);
    res.body = corps;
    return res;
  };
  return res;
}

async function sauvegarder(body: Record<string, unknown>): Promise<ReponseRoute> {
  const res = reponseRoute();
  const client = {
    guilds: {
      cache: new Map<string, unknown>([[GUILD, {
        id: GUILD,
        name: 'Serveur test',
        preferredLocale: 'en',
        channels: { cache: new Map<string, unknown>() },
        roles: { cache: new Map<string, unknown>() },
        members: { cache: new Map<string, unknown>(), fetch: mock(async () => null) },
      }]]),
    },
  } as unknown as Client;

  await handleChannelsManagementRoutes({
    req: requeteRoute(body),
    res,
    parts: ['api', 'dashboard', 'guilds', GUILD, 'channels-management'],
    url: new URL(`http://localhost/api/dashboard/guilds/${GUILD}/channels-management`),
    client,
    user: { userId: 'user-1', username: 'Admin' } as AuthClaims,
    guildId: GUILD,
    access: DASHBOARD_ACCESS_ADMIN as DashboardAccess,
    method: 'PATCH',
    auditUser: 'Admin',
    moduleKey: 'channels-management',
  });
  return res;
}

// ─────────────────────────────────────────────────────────────────────────────
// 11 & 12 — les deux bouts de la chaîne : l'écriture, et la trace du générateur
// ─────────────────────────────────────────────────────────────────────────────

describe('écriture — la route et la création du salon', () => {
  test('11 — la route REFUSE (400) une surcharge hors énumération, sans repli silencieux', async () => {
    // Deux régimes assumés pour la même donnée : TOLÉRANT en lecture (une valeur
    // fautive vaut « hérite », un panneau doit toujours sortir), REJETÉ en
    // écriture (sinon la page annonce « enregistré » et rien n'a changé).
    //
    // ÉCHOUE si `validateGeneratorPresentationOverrides` disparaît : la route
    // rendrait alors 200 et `normalizeTempVoiceGeneratorsInput` laisserait
    // tomber la valeur en silence — exactement le réglage fantôme à éviter.
    prismaMock.guild.findUnique = mock(async () => ({ tempVoiceEnabled: false }) as never);
    const ecrituresAvant = (prismaMock.guild.update.mock.calls as unknown[][]).length;

    const refus = await sauvegarder({
      tempVoiceEnabled: false,
      tempVoiceGenerators: [
        { channelId: GEN_V1, nameTemplate: 'Salon de {user}' },
        { channelId: GEN_V2, panelComponents: 'V3' },
      ],
    });

    expect(refus.statusCode).toBe(400);
    const erreur = String(JSON.parse(refus.body).error ?? '');
    // L'erreur doit NOMMER le générateur fautif et le champ : « invalide »
    // tout court laisserait chercher dans vingt-cinq générateurs.
    expect(erreur).toContain('panelComponents');
    expect(erreur).toContain('Générateur n°2');
    // Message en français, comme les autres erreurs de validation du dashboard.
    expect(erreur).toContain("n'est pas une valeur valide");
    expect(erreur).toContain("Rien n'a été enregistré");
    expect(erreur).not.toContain('Nothing was saved');
    // Rejet TOTAL : pas d'écriture partielle du générateur valide.
    expect((prismaMock.guild.update.mock.calls as unknown[][]).length).toBe(ecrituresAvant);

    // Témoin : la MÊME forme avec une valeur valide n'est pas refusée. Sans lui,
    // une route qui refuserait tout passerait l'assertion du 400.
    const accepte = await sauvegarder({
      tempVoiceEnabled: false,
      tempVoiceGenerators: [
        { channelId: GEN_V1, nameTemplate: 'Salon de {user}' },
        { channelId: GEN_V2, panelComponents: 'V1' },
      ],
    });
    expect(accepte.statusCode).not.toBe(400);
    // Et la surcharge valide est bien descendue jusqu'à l'écriture.
    // Le mock est type `[][]` : ses arguments ne sont pas decrits. On passe
    // par `unknown` plutot que de forcer une conversion entre deux types qui
    // ne se recouvrent pas — TypeScript refuse le raccourci, et il a raison.
    const ecrites = (prismaMock.guild.update.mock.calls as unknown as Array<[{ data?: Record<string, unknown> }]>)
      .at(-1)?.[0]?.data?.tempVoiceGenerators as Array<Record<string, unknown>> | undefined;
    expect(ecrites?.find((g) => g.channelId === GEN_V2)?.panelComponents).toBe('V1');
  }, 60_000);
});

// ─────────────────────────────────────────────────────────────────────────────
// 13 à 15 — L'INTERRUPTEUR : la sortie de secours
// ─────────────────────────────────────────────────────────────────────────────

describe('messages de validation en français', () => {
  test('12 — un corps non objet et une valeur hors liste sont refusés en français', () => {
    const nul = normalizeTempVoiceModPermissionsInput(null);
    expect(nul).toEqual({
      error: "tempVoiceModPermissions : objet attendu. Rien n'a été enregistré.",
      code: 'tv_object_expected',
      params: { field: 'tempVoiceModPermissions' },
    });

    const faux = normalizeTempVoiceModPermissionsInput({ panelMode: 'ZZZ' });
    expect('error' in faux && faux.error).toBe(
      "Mode du panneau (panelMode) : « ZZZ » n'est pas une valeur valide (attendu : " +
        "CLASSIC | FLAT). Rien n'a été enregistré.",
    );
  });
});
