import { describe, expect, test, mock, beforeEach } from 'bun:test';
import path from 'node:path';
import type { Client } from 'discord.js';
import { DASHBOARD_ACCESS_ADMIN, type AuthClaims, type DashboardAccess } from '../../api/shared.js';
import { PlanLockedError } from '../../services/core/moduleActivationService.js';
import { completeModuleMock } from '../helpers/moduleMock.js';
import { mockDashboardGate } from '../helpers/honoDashboard.js';

let inOnboardingResult = false;
const mockSetStatus = mock(async () => ({
  moduleKey: 'drops',
  enabled: true,
  enabledRequirements: [],
  disabledDependents: [],
  preparedOnly: inOnboardingResult,
}));

let guildRow: Record<string, unknown> | null = null;
const mockDb = {
  guild: {
    findUnique: mock(async () => guildRow),
    update: mock(async () => guildRow),
  },
  dashboardAuditLog: {
    create: mock(async () => ({})),
  },
  dropConfig: {
    findMany: mock(async () => ['XP', 'RPG_XP', 'CLAN_POINTS', 'COINS', 'RPG_ITEM'].map((type) => ({ id: `config-${type}`, type }))),
    createMany: mock(async () => ({ count: 0 })),
  },
  drop: {
    findMany: mock(async () => recentDropRows),
    // Premier appel : drops terminés ; second : ceux sans gagnant.
    groupBy: mock(async (args: { where: { claimCount?: number } }) => (args.where.claimCount === 0
      ? [{ type: 'XP', _count: { _all: 6 } }]
      : [{ type: 'XP', _count: { _all: 10 } }, { type: 'COINS', _count: { _all: 3 } }])),
  },
  rpgItem: {
    findMany: mock(async () => [{ id: 'epee', name: 'Lame du Crépuscule', emoji: 'E' }]),
  },
  dropClaim: {
    count: mock(async (_args?: unknown) => abandonedClaimCount),
    findMany: mock(async (_args?: unknown) => claimRows),
  },
};

const abandonedClaimCount = 0;
const claimRows: Array<Record<string, unknown>> = [];

const recentDropRows: Array<Record<string, unknown>> = [];

for (const dbPath of ['../../utils/db.ts', '../../utils/db.js']) {
  mock.module(path.resolve(__dirname, dbPath), () => ({
    default: mockDb,
    prisma: mockDb,
    prismaRead: mockDb,
  }));
}

const moduleActivationPath = path.resolve(__dirname, '../../services/core/moduleActivationService.ts');
for (const suffix of [
  '../../services/core/moduleActivationService.ts',
  '../../services/core/moduleActivationService.js',
]) {
  mock.module(path.resolve(__dirname, suffix), () => completeModuleMock(moduleActivationPath, {
    PlanLockedError,
    setDashboardModuleStatus: mockSetStatus,
  }));
}

const onboardingPath = path.resolve(__dirname, '../../services/core/onboardingGate.ts');
for (const suffix of [
  '../../services/core/onboardingGate.ts',
  '../../services/core/onboardingGate.js',
]) {
  mock.module(path.resolve(__dirname, suffix), () => completeModuleMock(onboardingPath, {
    isGuildInOnboarding: mock(async () => inOnboardingResult),
  }));
}

// Import après les mocks
mockDashboardGate(DASHBOARD_ACCESS_ADMIN, { userId: 'user-1', username: 'Admin' });
const { createDropsRouter } = await import('../../api/routes/dashboard/drops.js');

type MockRequest = { method: string; body: string; url?: string };
type MockResponse = { statusCode: number; body: string };

function createMockRequest(body: Record<string, unknown>, method = 'PUT', url?: string): MockRequest {
  return { method, body: JSON.stringify(body), url };
}

function createMockResponse(): MockResponse {
  return { statusCode: 0, body: '' };
}

/** Garde la forme des appels d'origine, mais passe par le routeur Hono. */
async function handleDropsRoutes(req: MockRequest, res: MockResponse, parts: string[], client: Client, ..._rest: unknown[]): Promise<boolean> {
  // L'URL de la requête porte la query ; sinon on la reconstitue depuis le chemin.
  const target = req.url && req.url.split('?')[0] === `/${parts.join('/')}` ? req.url : `/${parts.join('/')}`;
  const response = await createDropsRouter(client).request(target, {
    method: req.method,
    headers: { cookie: 'kotbo_session=test', 'content-type': 'application/json' },
    ...(req.method === 'GET' ? {} : { body: req.body }),
  });
  res.statusCode = response.status;
  res.body = await response.text();
  return response.status !== 404;
}

const mockClient = {
  guilds: {
    cache: new Map(),
  },
} as unknown as Client;

const mockUser: AuthClaims = {
  userId: 'user-1',
  username: 'Admin',
};

const mockAccess: DashboardAccess = DASHBOARD_ACCESS_ADMIN;

describe('handleDropsRoutes - onboarding et offres', () => {
  beforeEach(() => {
    mockSetStatus.mockClear();
    mockDb.guild.findUnique.mockClear();
    mockDb.guild.update.mockClear();
    inOnboardingResult = false;
    guildRow = {
      id: 'guild-123',
      dropsEnabled: false,
      dropChannelId: null,
      dropMentionRoleId: null,
      dropLifetimeMinutes: 60,
      dropDeleteAfterMinutes: 0,
    };
  });

  test('passe recordIntentWhenLocked: true lors de l onboarding', async () => {
    inOnboardingResult = true;

    const req = createMockRequest({
      dropsEnabled: true,
      dropChannelId: 'channel-1',
      dropLifetimeMinutes: 60,
    });
    const res = createMockResponse();
    const parts = ['api', 'dashboard', 'guilds', 'guild-123', 'drops'];

    const handled = await handleDropsRoutes(
      req,
      res,
      parts,
      mockClient,
      mockUser,
      'guild-123',
      mockAccess,
    );

    expect(handled).toBeTrue();
    expect(res.statusCode).toBe(200);
    expect(mockSetStatus).toHaveBeenCalledWith(
      'guild-123',
      'drops',
      true,
      'Dashboard',
      { recordIntentWhenLocked: true },
    );
  });

  test('intercepte PlanLockedError hors onboarding et renvoie 402 plan_locked au lieu de 500', async () => {
    inOnboardingResult = false;
    mockSetStatus.mockImplementationOnce(async () => {
      throw new PlanLockedError('drops', 'FREE', 'PRO');
    });

    const req = createMockRequest({
      dropsEnabled: true,
      dropChannelId: 'channel-1',
    });
    const res = createMockResponse();
    const parts = ['api', 'dashboard', 'guilds', 'guild-123', 'drops'];

    const handled = await handleDropsRoutes(
      req,
      res,
      parts,
      mockClient,
      mockUser,
      'guild-123',
      mockAccess,
    );

    expect(handled).toBeTrue();
    expect(res.statusCode).toBe(402);
    const data = JSON.parse(res.body);
    expect(data.code).toBe('plan_locked');
    expect(data.moduleKey).toBe('drops');
    expect(data.requiredPlan).toBe('PRO');
  });
});

describe('handleDropsRoutes - jackpot', () => {
  beforeEach(() => {
    mockDb.guild.update.mockClear();
    guildRow = {
      id: 'guild-123',
      dropsEnabled: true,
      dropChannelId: null,
      dropMentionRoleId: null,
      dropLifetimeMinutes: 60,
      dropDeleteAfterMinutes: 0,
      dropJackpotEnabled: false,
      dropJackpotChance: 20,
      dropJackpotMultiplier: 5,
    };
  });

  test('les réglages sont enregistrés, une valeur hors des choix retombe sur le défaut', async () => {
    const res = createMockResponse();
    await handleDropsRoutes(
      createMockRequest({ dropJackpotEnabled: true, dropJackpotChance: 50, dropJackpotMultiplier: 7 }),
      res,
      ['api', 'dashboard', 'guilds', 'guild-123', 'drops'],
      mockClient,
      mockUser,
      'guild-123',
      mockAccess,
    );

    expect(res.statusCode).toBe(200);
    expect(mockDb.guild.update).toHaveBeenCalledWith(expect.objectContaining({
      data: expect.objectContaining({ dropJackpotEnabled: true, dropJackpotChance: 50, dropJackpotMultiplier: 5 }),
    }));
  });
});

describe('handleDropsRoutes - mention réservée aux jackpots', () => {
  beforeEach(() => {
    mockDb.guild.update.mockClear();
    guildRow = {
      id: 'guild-123',
      dropsEnabled: true,
      dropChannelId: null,
      dropMentionRoleId: 'role-drops',
      dropMentionJackpotOnly: false,
      dropLifetimeMinutes: 60,
      dropDeleteAfterMinutes: 0,
    };
  });

  test('l\'option est enregistrée', async () => {
    const res = createMockResponse();
    await handleDropsRoutes(
      createMockRequest({ dropMentionJackpotOnly: true }),
      res,
      ['api', 'dashboard', 'guilds', 'guild-123', 'drops'],
      mockClient,
      mockUser,
      'guild-123',
      mockAccess,
    );

    expect(res.statusCode).toBe(200);
    expect(mockDb.guild.update).toHaveBeenCalledWith(expect.objectContaining({
      data: expect.objectContaining({ dropMentionRoleId: 'role-drops', dropMentionJackpotOnly: true }),
    }));
  });
});

describe('handleDropsRoutes - règles de ramassage', () => {
  beforeEach(() => {
    mockDb.guild.update.mockClear();
    guildRow = {
      id: 'guild-123',
      dropsEnabled: true,
      dropChannelId: null,
      dropMentionRoleId: null,
      dropMentionJackpotOnly: false,
      dropLifetimeMinutes: 60,
      dropDeleteAfterMinutes: 0,
      dropClaimRules: { dailyLimit: 0, minMemberDays: 7, requiredRoleId: null },
    };
  });

  test('une règle envoyée seule garde les autres', async () => {
    const res = createMockResponse();
    await handleDropsRoutes(
      createMockRequest({ dropClaimRules: { dailyLimit: 5 } }),
      res,
      ['api', 'dashboard', 'guilds', 'guild-123', 'drops'],
      mockClient,
      mockUser,
      'guild-123',
      mockAccess,
    );

    expect(res.statusCode).toBe(200);
    expect(mockDb.guild.update).toHaveBeenCalledWith(expect.objectContaining({
      data: expect.objectContaining({
        dropClaimRules: { dailyLimit: 5, minMemberDays: 7, requiredRoleId: null },
      }),
    }));
  });

  /** Serveur en cache avec ses rôles : l'API peut vérifier le rôle requis. */
  const clientAvecRoles = {
    guilds: { cache: new Map([['guild-123', { name: 'Serveur', roles: { cache: new Map([['role-vip', {}]]) } }]]) },
  } as unknown as Client;

  test('un rôle requis absent du serveur est refusé', async () => {
    const res = createMockResponse();
    await handleDropsRoutes(
      createMockRequest({ dropClaimRules: { requiredRoleId: 'role-inconnu' } }),
      res,
      ['api', 'dashboard', 'guilds', 'guild-123', 'drops'],
      clientAvecRoles,
      mockUser,
      'guild-123',
      mockAccess,
    );

    expect(res.statusCode).toBe(400);
    expect(mockDb.guild.update).not.toHaveBeenCalled();
  });

  test('un rôle requis présent sur le serveur est enregistré', async () => {
    const res = createMockResponse();
    await handleDropsRoutes(
      createMockRequest({ dropClaimRules: { requiredRoleId: 'role-vip' } }),
      res,
      ['api', 'dashboard', 'guilds', 'guild-123', 'drops'],
      clientAvecRoles,
      mockUser,
      'guild-123',
      mockAccess,
    );

    expect(res.statusCode).toBe(200);
  });

  test('un rôle supprimé depuis ne bloque pas l\'enregistrement des autres réglages', async () => {
    guildRow = { ...guildRow, dropClaimRules: { requiredRoleId: 'role-supprime' } };
    const res = createMockResponse();
    await handleDropsRoutes(
      createMockRequest({ dropLifetimeMinutes: 30 }),
      res,
      ['api', 'dashboard', 'guilds', 'guild-123', 'drops'],
      clientAvecRoles,
      mockUser,
      'guild-123',
      mockAccess,
    );

    expect(res.statusCode).toBe(200);
  });
});
