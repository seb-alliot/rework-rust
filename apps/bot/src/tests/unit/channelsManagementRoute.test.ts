import { describe, expect, test, mock, beforeEach } from 'bun:test';
import { IncomingMessage, ServerResponse } from 'node:http';
import { Socket } from 'node:net';
import path from 'node:path';
import { type Client } from 'discord.js';
import { DASHBOARD_ACCESS_ADMIN, type AuthClaims, type DashboardAccess } from '../../api/shared.js';
import { legacyModuleCall, mockDashboardGate, type LegacyModuleContext } from '../helpers/honoDashboard.js';
// Session et garde serveur simulées : la route est servie par Hono.
mockDashboardGate(
  { level: 'admin', canViewDashboard: true, canModerateContent: true, canManageSettings: true, canManageTutoring: true },
  { userId: 'user-1', username: 'Admin' },
);

/**
 * Réservation et renommage d'un salon temporaire depuis le dashboard.
 *
 * L'écouteur et cette route accordent les mêmes droits par deux chemins
 * différents : les correctifs appliqués à l'un ne valaient rien tant que
 * l'autre restait en place. Les cas couverts ici sont ceux où la route ouvrait
 * le salon plus largement que sa catégorie, ou annonçait une modification que
 * Discord avait refusée.
 *
 * Ne pas mocker `../../utils/logger` ici : `mock.module` est global au process,
 * et le mock fuiterait dans les autres fichiers de test.
 */

const GUILD = '100000000000000000';
const CHANNEL = '400000000000000000';

const tempVoiceRow: Record<string, unknown> | null = null;
const mockDb = {
  tempVoiceChannel: {
    findMany: mock(async () => [tempVoiceRow]),
    findUnique: mock(async () => tempVoiceRow),
    update: mock(async () => tempVoiceRow),
    delete: mock(async () => ({})),
  },
  dashboardAuditLog: { create: mock(async () => ({})) },
  guild: { findUnique: mock(async () => null), update: mock(async () => ({})) },
  // Tables separees, une ligne par serveur : la route les lit en `Promise.all`
  // avec la guilde, donc leur absence du mock faisait echouer tout `GET`.
  tempVoiceAccessRequestConfig: {
    findUnique: mock(async () => null),
    upsert: mock(async () => ({})),
  },
  tempVoiceModPermissionsConfig: {
    findUnique: mock(async () => null),
    upsert: mock(async () => ({})),
  },
};

for (const dbPath of ['../../utils/db.ts', '../../utils/db.js']) {
  mock.module(path.resolve(__dirname, dbPath), () => ({
    default: mockDb,
    prisma: mockDb,
    prismaRead: mockDb,
  }));
}

// Import après les mocks
const { createChannelsManagementRouter } = await import('../../api/routes/dashboard/modules/channels-management.js');
const handleChannelsManagementRoutes = (ctx: LegacyModuleContext & { client: unknown }) =>
  legacyModuleCall(createChannelsManagementRouter(ctx.client as never), ctx);
const { MAX_ADDITIONAL_GENERATORS } = await import('../../services/features/tempVoiceService.js');

function createMockRequest(body: Record<string, unknown>): IncomingMessage {
  const socket = new Socket();
  const req = new IncomingMessage(socket);
  req.method = 'PATCH';
  req.url = `/api/dashboard/guilds/${GUILD}/channels-management/temp-voice/channels/${CHANNEL}`;
  req.headers = { 'content-type': 'application/json' };
  req.push(JSON.stringify(body));
  req.push(null);
  return req;
}

interface MockResponse extends ServerResponse {
  body: string;
}

function createMockResponse(): MockResponse {
  const socket = new Socket();
  const res = new ServerResponse(new IncomingMessage(socket)) as MockResponse;

  let _statusCode = 200;
  let _body = '';

  Object.defineProperty(res, 'statusCode', {
    get: () => _statusCode,
    set: (code: number) => { _statusCode = code; },
  });

  res.setHeader = () => res;
  res.getHeader = () => undefined;
  res.writeHead = (statusCode: number) => { _statusCode = statusCode; return res; };
  res.end = (chunk?: unknown) => {
    if (chunk) _body += String(chunk);
    res.body = _body;
    return res;
  };

  return res;
}

describe('création des générateurs additionnels depuis le dashboard', () => {
  /**
   * Serveur vide : tout salon demandé par la page doit être créé.
   *
   * Le cache accueille ce que `create` vient de poser, comme le fait
   * `ChannelManager`, sans quoi la route recréerait la catégorie partagée à
   * chaque tour de boucle et ce test mesurerait autre chose que le plafond.
   */
  function mockEmptyGuild() {
    const created: Array<{ id: string; name: string; type: number; parentId: string | null }> = [];
    const cache = new Map<string, { id: string; name: string; type: number; parentId: string | null }>();

    const guild = {
      id: GUILD,
      name: 'Serveur test',
      preferredLocale: 'fr',
      channels: {
        cache: Object.assign(cache, {
          find: (predicate: (channel: { id: string; name: string; type: number; parentId: string | null }) => boolean) =>
            [...cache.values()].find(predicate),
        }),
        create: mock(async (payload: { name: string; type: number; parent?: string }) => {
          const channel = {
            id: `9${String(created.length + 1).padStart(17, '0')}`,
            name: payload.name,
            type: payload.type,
            parentId: payload.parent ?? null,
          };
          created.push(channel);
          cache.set(channel.id, channel);
          return channel;
        }),
      },
      roles: { cache: new Map<string, unknown>() },
      members: { cache: new Map<string, unknown>(), fetch: mock(async () => null) },
    };
    return { created, client: { guilds: { cache: new Map<string, unknown>([[GUILD, guild]]) } } as unknown as Client };
  }

  async function saveSettings(client: Client, body: Record<string, unknown>) {
    const res = createMockResponse();
    await handleChannelsManagementRoutes({
      req: createMockRequest(body),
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

  test('borne la création au plafond des générateurs additionnels', async () => {
    // Le plafond ne jouait qu'à l'enregistrement : la boucle de création, elle,
    // parcourait le tableau entier. Un corps de requête à deux cents entrées
    // vides faisait donc créer deux cents salons pour n'en garder que vingt-cinq.
    const { created, client } = mockEmptyGuild();

    const res = await saveSettings(client, {
      tempVoiceEnabled: true,
      tempVoiceChannelId: '500000000000000000',
      tempVoiceCategoryId: '600000000000000000',
      tempVoiceGenerators: Array.from({ length: MAX_ADDITIONAL_GENERATORS + 175 }, () => ({})),
    });

    expect(res.statusCode).toBe(200);
    const generators = created.filter((channel) => channel.name === '➕ Créer un salon');
    expect(generators).toHaveLength(MAX_ADDITIONAL_GENERATORS);
  });
});

describe('reglages de presentation du panneau des salons temporaires', () => {
  /**
   * Cinq reglages d'affichage stockes en base sous forme de chaines libres
   * (`String @default(...)`), lus et ecrits par la route. Rien dans le schema
   * n'empeche une chaine hors union d'y arriver : un renommage cote dashboard,
   * une migration a moitie jouee, un appel direct a l'API. Les deux sens sont
   * donc bornes, et ces deux tests mesurent ce bornage — sans eux, une valeur
   * invalide serait rendue telle quelle au panneau et le reglage deviendrait
   * fantome sans que rien ne le signale.
   */
  const PANEL_DEFAULTS = {
    panelMode: 'CLASSIC',
    stateLayout: 'GRID3',
    stateColors: 'NEUTRAL',
    panelComponents: 'V2',
    reservationFallbackMode: 'ANY_ROLE',
  } as const;

  const GUILD_CONFIG_ROW = {
    autoThreadEnabled: false,
    autoThreadChannels: [],
    autoThreadBotsEnabled: false,
    statsEnabled: false,
    statsConfig: null,
    tempVoiceEnabled: true,
    tempVoiceChannelId: null,
    tempVoiceCategoryId: null,
    tempVoiceNameTemplate: 'Salon de {user}',
    tempVoiceRequiredRoleId: null,
    tempVoiceDefaults: null,
    tempVoiceGenerators: null,
    honeypotEnabled: false,
    honeypotChannelId: null,
    honeypotSanction: 'WARN',
    honeypotReinvite: false,
    wordStatsEnabled: false,
  };

  /** Ligne complete de `TempVoiceModPermissionsConfig`, surchargeable champ par champ. */
  function modPermissionsRow(overrides: Record<string, unknown>) {
    return {
      guildId: GUILD,
      canRename: true,
      canChangeLimit: true,
      canLock: true,
      canChangeWriteMode: true,
      canKickOrBan: true,
      canReserve: true,
      canTransfer: true,
      panelCompactMode: false,
      reservableRoleIds: [],
      reservationOverflow: 'ASK',
      reservationFallbackChannelId: null,
      ...PANEL_DEFAULTS,
      ...overrides,
    };
  }

  beforeEach(() => {
    mockDb.guild.findUnique = mock(async () => GUILD_CONFIG_ROW as never);
    mockDb.guild.update = mock(async () => ({}));
    mockDb.tempVoiceAccessRequestConfig.findUnique = mock(async () => null);
    mockDb.tempVoiceModPermissionsConfig.findUnique = mock(async () => null);
    mockDb.tempVoiceModPermissionsConfig.upsert = mock(async () => ({}));
  });

  const emptyClient = () => ({
    guilds: {
      cache: new Map<string, unknown>([[GUILD, {
        id: GUILD,
        name: 'Serveur test',
        preferredLocale: 'fr',
        channels: { cache: new Map<string, unknown>() },
        roles: { cache: new Map<string, unknown>() },
        members: { cache: new Map<string, unknown>(), fetch: mock(async () => null) },
      }]]),
    },
  } as unknown as Client);

  async function callRoute(method: 'GET' | 'PATCH', body: Record<string, unknown>) {
    const res = createMockResponse();
    await handleChannelsManagementRoutes({
      req: createMockRequest(body),
      res,
      parts: ['api', 'dashboard', 'guilds', GUILD, 'channels-management'],
      url: new URL(`http://localhost/api/dashboard/guilds/${GUILD}/channels-management`),
      client: emptyClient(),
      user: { userId: 'user-1', username: 'Admin' } as AuthClaims,
      guildId: GUILD,
      access: DASHBOARD_ACCESS_ADMIN as DashboardAccess,
      method,
      auditUser: 'Admin',
      moduleKey: 'channels-management',
    });
    return res;
  }

  /**
   * Une valeur hors union est REJETÉE, elle ne retombe pas sur le défaut.
   *
   * Les cinq réglages de présentation ne décident d'aucune action : ils
   * décident de l'apparence du panneau. Les rabattre en silence donnerait un
   * réglage qui ne s'enregistre pas — la page annonce « enregistré », et le
   * panneau ne change pas. Un 400 est plus honnête. C'est une divergence
   * assumée avec `reservationOverflow`, qui retombe sur `ASK` parce qu'une
   * valeur inconnue y déclencherait sinon un déplacement ou une déconnexion
   * que personne n'a choisis.
   */
  test('une valeur hors union est rejetee, et rien n est ecrit', async () => {
    const avant = (mockDb.tempVoiceModPermissionsConfig.upsert.mock.calls as unknown[][]).length;

    const res = await callRoute('PATCH', {
      tempVoiceModPermissions: modPermissionsRow({
        panelMode: 'PLEIN_ECRAN',
        stateLayout: 'GRID9',
        stateColors: 'RAINBOW',
        panelComponents: 'V3',
        reservationFallbackMode: 'WHATEVER',
      }),
    });

    expect(res.statusCode).toBe(400);
    expect(JSON.parse(res.body).error).toBeTruthy();
    // Le rejet doit être total : pas d'écriture partielle des champs valides.
    expect((mockDb.tempVoiceModPermissionsConfig.upsert.mock.calls as unknown[][]).length).toBe(avant);
  });

  test('PATCH tempVoiceDefaults : visibilite et reglagesPerso valides conserves, visibilite inconnue => tous', async () => {
    const ecrit = async (tempVoiceDefaults: Record<string, unknown>) => {
      mockDb.guild.update = mock(async () => ({}));
      const res = await callRoute('PATCH', { tempVoiceDefaults });
      expect(res.statusCode).toBe(200);
      const calls = mockDb.guild.update.mock.calls as unknown as Array<[{ data: { tempVoiceDefaults: Record<string, unknown> } }]>;
      return calls[0]![0].data.tempVoiceDefaults;
    };

    const garde = await ecrit({ visibilite: 'prive', reglagesPerso: false });
    expect(garde.visibilite).toBe('prive');
    expect(garde.reglagesPerso).toBe(false);

    const rabattu = await ecrit({ visibilite: 'nimporte' });
    expect(rabattu.visibilite).toBe('tous');
  });
});
