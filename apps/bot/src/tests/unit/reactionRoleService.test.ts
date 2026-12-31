import { beforeEach, describe, expect, mock, test } from 'bun:test';
import path from 'node:path';
import { PermissionFlagsBits, RESTJSONErrorCodes, type Client } from 'discord.js';
import { completeModuleMock } from '../helpers/moduleMock.js';

const prismaMock = {
  reactionRoleMenu: {
    findFirst: mock(async () => null as Record<string, unknown> | null),
    findUnique: mock(async () => null as Record<string, unknown> | null),
    findMany: mock(async () => [] as Array<Record<string, unknown>>),
    create: mock(async () => ({ id: 'menu-1' })),
    update: mock(async () => ({ id: 'menu-1' })),
    delete: mock(async () => ({})),
  },
  // Dernière alerte « rôle bloqué » déjà envoyée au propriétaire.
  notification: {
    findFirst: mock(async () => null as { updatedAt: Date } | null),
  },
};

// Le service résout la langue du serveur avant de répondre : sans ce cache
// neutralisé, la résolution retomberait sur l'anglais et les messages attendus
// ici ne seraient plus les bons.
const cacheMock = {
  cache: {
    get: mock(async () => null),
    set: mock(async () => undefined),
  },
  getCachedGuild: mock(async () => ({ language: 'fr' })),
  getCachedDashboardSettings: mock(async () => null),
};

// Un rôle bloqué prévient le staff : l'envoi réel tirerait toute l'API.
const notifyMock = mock(async () => ({ notification: null, dm: 'off' }));
const notifyModule = () => completeModuleMock(
  path.resolve(import.meta.dir, '../../services/notifications/notifyService.ts'),
  { notify: notifyMock, dashboardLink: (link: string) => link },
);

// Chaque prise ou retrait compte pour Analytics.
const recordReactionRoleChange = mock(async () => undefined);

for (const extension of ['ts', 'js']) {
  mock.module(path.resolve(import.meta.dir, `../../services/analytics/reactionRoleStatsService.${extension}`), () => ({ recordReactionRoleChange }));
  mock.module(path.resolve(import.meta.dir, `../../services/notifications/notifyService.${extension}`), notifyModule);
  mock.module(path.resolve(import.meta.dir, `../../utils/db.${extension}`), () => ({
    default: prismaMock,
    prisma: prismaMock,
    prismaRead: prismaMock,
  }));
  mock.module(path.resolve(import.meta.dir, `../../utils/cache.${extension}`), () => cacheMock);
}

const {
  buildMenuMessage,
  sendOrUpdateMenuMessage,
  getBotRoleAccess,
  buttonLabelWithCount,
  menuDescription,
  normalizeButtonStyle,
} = await import('../../services/features/reactionRoleService.js');

/** Position du rôle le plus haut du bot dans le faux serveur. */
const BOT_TOP_POSITION = 10;

/**
 * Serveur où le bot a « Gérer les rôles ». `positions` place un rôle ; un rôle
 * absent de la liste est sous le bot.
 */
function fakeGuild(positions: Record<string, number> = {}, adminRoleIds: string[] = []) {
  return {
    id: 'guild-1',
    ownerId: 'owner-1',
    roles: {
      cache: {
        get: (id: string) => ({
          id, name: id, managed: false, position: positions[id] ?? 1,
          permissions: { bitfield: adminRoleIds.includes(id) ? PermissionFlagsBits.Administrator : 0n },
        }),
      },
      fetch: mock(async () => null),
    },
    members: {
      me: { permissions: { has: () => true }, roles: { highest: { position: BOT_TOP_POSITION } } },
    },
  };
}

describe('reactionRoleService', () => {
  beforeEach(() => {
    prismaMock.reactionRoleMenu.findFirst.mockReset();
    prismaMock.reactionRoleMenu.findUnique.mockReset();
    prismaMock.reactionRoleMenu.create.mockReset();
    prismaMock.reactionRoleMenu.update.mockReset();
    prismaMock.reactionRoleMenu.delete.mockReset();
    prismaMock.reactionRoleMenu.findMany.mockReset();
    prismaMock.reactionRoleMenu.findMany.mockResolvedValue([]);
    prismaMock.notification.findFirst.mockReset();
    prismaMock.notification.findFirst.mockResolvedValue(null);
    notifyMock.mockClear();
    recordReactionRoleChange.mockClear();
  });

  test('la copie d’un menu porte son identifiant et n’affiche pas de nombres', () => {
    const menu = {
      id: 'menu-1', title: 'Couleurs', description: 'Choisis', embedColor: null, showCounts: true, buttonMode: 'toggle',
      options: [{ label: 'Bleu', roleId: 'role-1' }],
    };
    const { rows } = buildMenuMessage(fakeGuild() as never, menu as never, 'fr', { copy: true });
    expect(rows[0]!.toJSON().components[0]).toMatchObject({ custom_id: 'role_toggle:role-1:0:menu-1', label: 'Bleu' });
  });

  test('lit ce que le bot peut attribuer : permission et position de son rôle le plus haut', async () => {
    expect(await getBotRoleAccess(fakeGuild() as never)).toEqual({ canManageRoles: true, topPosition: BOT_TOP_POSITION });
  });

  test('une couleur inconnue retombe sur le gris', () => {
    expect(normalizeButtonStyle('arc-en-ciel')).toBe('secondary');
    expect(normalizeButtonStyle(undefined, 'danger')).toBe('danger');
    expect(normalizeButtonStyle('success')).toBe('success');
  });

});

describe('texte du message d’un menu', () => {
  test('un texte saisi par le staff remplace le texte par défaut', () => {
    expect(menuDescription('Choisis tes jeux', [], 'toggle', 'fr')).toBe('Choisis tes jeux');
  });

  test('sans texte saisi, le message explique ce que font les boutons', () => {
    const fallback = menuDescription(null, [], 'exclusive', 'fr');
    expect(fallback).toBe(menuDescription('', [], 'exclusive', 'fr'));
    expect(fallback.length).toBeGreaterThan(0);
  });

});

describe('nombre de membres sur les boutons', () => {
  test('ajoute au texte du bouton le nombre de membres qui ont le rôle', () => {
    expect(buttonLabelWithCount('Rouge', 12)).toBe('Rouge · 12');
  });

  test('sans nombre connu, le texte reste tel quel', () => {
    expect(buttonLabelWithCount('Rouge', undefined)).toBe('Rouge');
  });

  test('un texte long est raccourci pour que le nombre tienne dans la limite Discord de 80 caractères', () => {
    const label = buttonLabelWithCount('a'.repeat(80), 1234);
    expect(label).toHaveLength(80);
    expect(label.endsWith(' · 1234')).toBeTrue();
  });

});

describe('message publié d’un menu', () => {
  test('l’embed ne porte pas d’heure : elle changerait à chaque mise à jour des nombres', async () => {
    const send = mock(async () => ({ id: 'message-1' }));
    const channel = { isTextBased: () => true, send, messages: { fetch: mock(async () => null) } };
    const guild = {
      id: 'guild-1',
      preferredLocale: 'fr',
      channels: { cache: { get: () => channel }, fetch: mock(async () => channel) },
      roles: { cache: { get: () => undefined } },
    };
    const client = { guilds: { cache: { get: () => guild }, fetch: mock(async () => guild) } } as unknown as Client;
    prismaMock.reactionRoleMenu.findUnique.mockResolvedValueOnce({
      id: 'menu-1',
      guildId: 'guild-1',
      channelId: 'channel-1',
      messageId: null,
      title: 'Couleurs',
      buttonMode: 'toggle',
      description: null,
      showCounts: false,
      embedColor: null,
      options: [{ label: 'Rouge', roleId: 'rouge' }],
    });

    await sendOrUpdateMenuMessage(client, 'menu-1');

    const payload = (send.mock.calls[0] as unknown as [{ embeds: Array<{ data: { timestamp?: string } }> }])[0];
    expect(payload.embeds[0].data.timestamp).toBeUndefined();
  });

  /** Menu déjà publié dont la lecture du message suit `fetchMessage`. */
  function publishedMenu(fetchMessage: () => Promise<unknown>) {
    const send = mock(async () => ({ id: 'message-2' }));
    const channel = { isTextBased: () => true, send, messages: { fetch: mock(fetchMessage) } };
    const guild = {
      id: 'guild-1',
      preferredLocale: 'fr',
      channels: { cache: { get: () => channel }, fetch: mock(async () => channel) },
      roles: { cache: { get: () => undefined } },
    };
    const client = { guilds: { cache: { get: () => guild }, fetch: mock(async () => guild) } } as unknown as Client;
    prismaMock.reactionRoleMenu.findUnique.mockResolvedValueOnce({
      id: 'menu-1',
      guildId: 'guild-1',
      channelId: 'channel-1',
      messageId: 'message-1',
      title: 'Couleurs',
      buttonMode: 'toggle',
      description: null,
      showCounts: true,
      embedColor: null,
      options: [{ label: 'Rouge', roleId: 'rouge' }],
    });
    return { client, send };
  }

  const gone = (code: number) => async () => { throw Object.assign(new Error('gone'), { code }); };

  test('la mise à jour des nombres ne republie pas un message effacé par le staff', async () => {
    const { client, send } = publishedMenu(gone(RESTJSONErrorCodes.UnknownMessage));

    await sendOrUpdateMenuMessage(client, 'menu-1', { repost: false });

    expect(send).not.toHaveBeenCalled();
  });

  test('republié par le staff, un menu dont le message a disparu repart dans son salon', async () => {
    const { client, send } = publishedMenu(gone(RESTJSONErrorCodes.UnknownMessage));

    await sendOrUpdateMenuMessage(client, 'menu-1');

    expect(send).toHaveBeenCalledTimes(1);
    expect(prismaMock.reactionRoleMenu.update).toHaveBeenCalledWith({
      where: { id: 'menu-1' },
      data: { messageId: 'message-2' },
    });
  });

  test('une modification refusée n’envoie pas de second panneau', async () => {
    const edit = mock(async () => { throw new Error('Discord indisponible'); });
    const { client, send } = publishedMenu(async () => ({ edit }));

    await sendOrUpdateMenuMessage(client, 'menu-1');

    expect(edit).toHaveBeenCalledTimes(1);
    expect(send).not.toHaveBeenCalled();
  });

  test('un message illisible pour une autre raison qu’une suppression n’est pas republié', async () => {
    const { client, send } = publishedMenu(gone(RESTJSONErrorCodes.MissingAccess));

    await sendOrUpdateMenuMessage(client, 'menu-1');

    expect(send).not.toHaveBeenCalled();
  });
});
