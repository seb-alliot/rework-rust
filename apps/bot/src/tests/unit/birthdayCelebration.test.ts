/**
 * Balayage des anniversaires : une seule fête par an, même relancé ou après une
 * date ressaisie, une date oubliée seulement quand Discord confirme le départ,
 * et une annonce manquée reprise dans la journée.
 */
import { beforeEach, describe, expect, mock, test } from 'bun:test';
import path from 'node:path';
import { DiscordAPIError, RESTJSONErrorCodes, type Client } from 'discord.js';
import { completeModuleMock } from '../helpers/moduleMock.js';

const GUILD_ID = '987654321098765432';
const USER_ID = '123456789012345678';
const CHANNEL_ID = '222222222222222222';
const STAFF_CHANNEL_ID = '333333333333333333';
const CALENDAR_CHANNEL_ID = '777777777777777777';
const CALENDAR_MESSAGE_ID = '888888888888888888';

/** 14 juillet 2027, midi à Paris. */
const NOW = new Date('2027-07-14T10:00:00Z');

type Row = { id: string; guildId: string; userId: string; day: number; month: number; lastCelebratedYear: number | null };
type Celebration = { guildId: string; userId: string; year: number; announcedAt: Date | null; announceAttempts: number; createdAt: Date };

let rows: Row[] = [];
let celebrations: Celebration[];
let config: Record<string, unknown>;
let moduleOn = true;
/** Membres encore sur le serveur. */
let present: Set<string>;
let membersFail = false;
let announceFails = false;
let dmClosed = false;
/** Taille de chaque demande de membres envoyée à Discord. */
let memberBatches: number[];
/** Horloge de la base, pour `createdAt`. */
let clock = NOW;
/** Relecture du message du calendrier : trouvé, supprimé ou panne. */
let calendarFetch: 'found' | 'deleted' | 'outage';

const send = mock(async () => {
  if (announceFails) throw new Error('Missing Access');
  return { id: '555555555555555555' };
});
const staffSend = mock(async (_options: { content: string; allowedMentions: unknown }) => ({ id: '666666666666666666' }));
const dmSend = mock(async (_options: { content: string }) => {
  if (dmClosed) throw new Error('Cannot send messages to this user');
  return {};
});
const creditBalance = mock(async () => 0);
const createXpBoost = mock(async (_guildId: string, _input: unknown, _by: string) => ({ id: 'boost' }));
const calendarSend = mock(async (_options: unknown) => ({ id: CALENDAR_MESSAGE_ID }));
const calendarEdit = mock(async (_options: unknown) => ({ id: CALENDAR_MESSAGE_ID }));
const calendarSave = mock(async (_args: unknown) => ({}));

function unknownMessage(): DiscordAPIError {
  return Object.assign(Object.create(DiscordAPIError.prototype) as DiscordAPIError, { code: RESTJSONErrorCodes.UnknownMessage });
}

type DateFilter = { OR?: Array<{ day: number; month: number }> };
// Seul le filtre de dates est appliqué : le reste du tri se lit dans le service.
const findMany = mock(async (args?: { where?: DateFilter }) => rows
  .filter((row) => !args?.where?.OR || args.where.OR.some((date) => date.day === row.day && date.month === row.month))
  .map((row) => ({ ...row })));

/** Filtre Prisma réduit aux formes qu'emploie le service sur les traces de fête. */
function matches(row: Celebration, where: Record<string, unknown>): boolean {
  return Object.entries(where).every(([field, condition]) => {
    const value = row[field as keyof Celebration];
    if (condition === null) return value === null;
    if (typeof condition !== 'object' || condition instanceof Date) return value === condition;
    const { in: list, gte } = condition as { in?: unknown[]; gte?: Date };
    if (list) return list.includes(value);
    if (gte) return value instanceof Date && value >= gte;
    return true;
  });
}

const prismaMock = {
  memberBirthday: {
    findMany,
    updateMany: mock(async ({ where, data }: { where: { id: string }; data: { lastCelebratedYear: number } }) => {
      const row = rows.find((r) => r.id === where.id);
      if (row) row.lastCelebratedYear = data.lastCelebratedYear;
      return { count: row ? 1 : 0 };
    }),
    deleteMany: mock(async ({ where }: { where: { id: string } }) => {
      const before = rows.length;
      rows = rows.filter((r) => r.id !== where.id);
      return { count: before - rows.length };
    }),
  },
  birthdayConfig: {
    findUnique: mock(async () => config),
    // Le rappel cherche les serveurs qui ont un salon de rappel, le calendrier ceux qui ont un salon de calendrier.
    findMany: mock(async ({ where }: { where: { reminderChannelId?: unknown; calendarChannelId?: unknown } }) => {
      if (where.reminderChannelId && config.reminderChannelId) {
        return [{ guildId: GUILD_ID, reminderChannelId: config.reminderChannelId, announceHour: config.announceHour, lastReminderOn: null }];
      }
      if (where.calendarChannelId && config.calendarChannelId) {
        return [{ guildId: GUILD_ID, calendarChannelId: config.calendarChannelId, calendarMessageId: CALENDAR_MESSAGE_ID, calendarKey: null }];
      }
      return [];
    }),
    updateMany: mock(async () => ({ count: 1 })),
    update: calendarSave,
  },
  birthdayAnnouncement: {
    create: mock(async () => ({})),
    deleteMany: mock(async () => ({ count: 0 })),
  },
  // Clé primaire (serveur, membre, année) : `skipDuplicates` ne compte que la première trace.
  birthdayCelebration: {
    createMany: mock(async ({ data }: { data: Array<{ guildId: string; userId: string; year: number }> }) => {
      const [entry] = data;
      if (celebrations.some((row) => row.guildId === entry.guildId && row.userId === entry.userId && row.year === entry.year)) return { count: 0 };
      celebrations.push({ ...entry, announcedAt: null, announceAttempts: 0, createdAt: clock });
      return { count: 1 };
    }),
    findMany: mock(async ({ where }: { where: Record<string, unknown> }) => celebrations.filter((row) => matches(row, where)).map((row) => ({ ...row }))),
    updateMany: mock(async ({ where, data }: { where: Record<string, unknown>; data: { announcedAt?: Date | null; announceAttempts?: { increment: number } } }) => {
      const hit = celebrations.filter((row) => matches(row, where));
      for (const row of hit) {
        if ('announcedAt' in data) row.announcedAt = data.announcedAt ?? null;
        if (data.announceAttempts) row.announceAttempts += data.announceAttempts.increment;
      }
      return { count: hit.length };
    }),
  },
};

function mockerModule(relatif: string, overrides: Record<string, unknown>): void {
  const source = path.resolve(import.meta.dir, `${relatif}.ts`);
  for (const suffixe of ['.ts', '.js']) {
    mock.module(path.resolve(import.meta.dir, `${relatif}${suffixe}`), () => completeModuleMock(source, overrides));
  }
}

mockerModule('../../utils/db', { default: prismaMock, prisma: prismaMock, prismaRead: prismaMock });
mockerModule('../../utils/timezone', { resolveGuildTimezone: async () => 'Europe/Paris' });
mockerModule('../../utils/i18n', { resolveGuildLocale: async () => 'fr' });
mockerModule('../../services/core/moduleGate', { isModuleEnabled: async () => moduleOn });
mockerModule('../../services/features/workflow/temporaryRoles', { grantAutomaticRole: async () => undefined });
mockerModule('../../services/features/economyService', {
  adminSpawnItem: async () => undefined,
  creditBalance,
  getOrCreateEconomyConfig: async () => ({ enabled: true }),
  getOrCreateRpgProfile: async () => ({ id: 'profil' }),
});
mockerModule('../../services/progression/levelingService', { addXp: async () => undefined });
mockerModule('../../services/progression/xpBoostService', { createXpBoost });
mockerModule('../../services/moderation/memberIdentityService', { getMemberIdentities: async () => new Map() });
mockerModule('../../services/features/birthdayCalendarImage', { renderBirthdayCalendar: async () => Buffer.alloc(0) });

const { refreshBirthdayCalendars } = await import('../../services/features/birthdayService.js');

function client(): Client {
  const calendarChannel = {
    isSendable: () => true,
    send: calendarSend,
    messages: {
      fetch: async () => {
        if (calendarFetch === 'deleted') throw unknownMessage();
        if (calendarFetch === 'outage') throw new Error('503');
        return { edit: calendarEdit };
      },
    },
  };
  const channel = async (id: string) => {
    if (id === STAFF_CHANNEL_ID) return { isSendable: () => true, send: staffSend };
    if (id === CALENDAR_CHANNEL_ID) return calendarChannel;
    return { isSendable: () => true, send };
  };
  const guild = {
    id: GUILD_ID,
    name: 'Atelier',
    members: {
      fetch: async ({ user }: { user: string[] }) => {
        if (membersFail) throw new Error('503');
        memberBatches.push(user.length);
        return new Map(user.filter((id) => present.has(id)).map((id) => [id, { id, guild, send: dmSend }]));
      },
    },
    channels: { fetch: channel },
  };
  return { guilds: { cache: new Map([[GUILD_ID, guild]]) }, channels: { fetch: channel } } as unknown as Client;
}

async function drawCalendars(at: Date): Promise<void> {
  clock = at;
  await refreshBirthdayCalendars(client(), at);
}

beforeEach(() => {
  rows = [{ id: 'b1', guildId: GUILD_ID, userId: USER_ID, day: 14, month: 7, lastCelebratedYear: null }];
  celebrations = [];
  moduleOn = true;
  config = {
    guildId: GUILD_ID,
    channelId: CHANNEL_ID,
    roleId: null,
    message: null,
    extraMessages: [],
    groupMessage: null,
    announceHour: 9,
    embedEnabled: false,
    embedColor: null,
    imageUrl: null,
    wishButton: true,
    dmEnabled: false,
    dmMessage: null,
    reminderChannelId: null,
    calendarChannelId: null,
    giftCoins: 50,
    giftXp: 0,
    giftRoleId: null,
    giftItemId: null,
    memberGifts: false,
  };
  present = new Set([USER_ID]);
  membersFail = false;
  announceFails = false;
  dmClosed = false;
  memberBatches = [];
  calendarFetch = 'found';
  for (const spy of [calendarSend, calendarEdit, calendarSave]) spy.mockClear();
  send.mockClear();
  staffSend.mockClear();
  dmSend.mockClear();
  creditBalance.mockClear();
  createXpBoost.mockClear();
  findMany.mockClear();
});

describe('calendrier du mois', () => {
  test('le message en place est réécrit, sans en publier un second', async () => {
    config.calendarChannelId = CALENDAR_CHANNEL_ID;
    await drawCalendars(NOW);

    expect(calendarEdit).toHaveBeenCalledTimes(1);
    expect(calendarSend).not.toHaveBeenCalled();
  });

  test('message supprimé : un nouveau calendrier est publié', async () => {
    config.calendarChannelId = CALENDAR_CHANNEL_ID;
    calendarFetch = 'deleted';
    await drawCalendars(NOW);

    expect(calendarSend).toHaveBeenCalledTimes(1);
    expect(calendarSave).toHaveBeenCalledTimes(1);
  });

  test('Discord injoignable : ni doublon, ni jour marqué comme fait', async () => {
    config.calendarChannelId = CALENDAR_CHANNEL_ID;
    calendarFetch = 'outage';
    await drawCalendars(NOW);

    expect(calendarSend).not.toHaveBeenCalled();
    expect(calendarSave).not.toHaveBeenCalled();
  });
});
