import type { Client } from 'discord.js';
import { kotboEventBus } from '@kotbo/core';
import { logger } from '../utils/logger.js';
import { tellRustBot } from '../services/core/askRustBot.js';
import { getKnownGuildNames, guildTagBadgeUrl } from '../services/core/serverTagService.js';

const advancedLogsRegisteredClients = new WeakSet<Client>();

export function registerAdvancedLogsListener(client: Client): void {
  if (advancedLogsRegisteredClients.has(client)) {
    logger.warn('Logs', 'Écouteur de logs avancés déjà enregistré, double enregistrement ignoré.');
    return;
  }
  advancedLogsRegisteredClients.add(client);

  kotboEventBus.subscribe('member:tag', async (payload) => {
    const guild = client.guilds.cache.get(payload.guildId);
    if (!guild) return;
    if (payload.oldTag === payload.newTag && payload.oldGuildId === payload.newGuildId) return;

    const idsToResolve = [payload.oldGuildId, payload.newGuildId].filter((id): id is string => Boolean(id));
    const serverNames = idsToResolve.length > 0 ? await getKnownGuildNames(client, idsToResolve) : new Map<string, string>();
    // Le tag est suivi ici pour les automatisations aussi ; le bot Rust n'en écrit que le journal.
    const shown = (tag: string | null, id: string | null) =>
      tag && id ? { tag, server: serverNames.get(id) ?? id } : null;
    tellRustBot('logs', 'server_tag_changed', payload.guildId, {
      userId: payload.userId,
      userTag: payload.userTag,
      old: shown(payload.oldTag, payload.oldGuildId),
      new: shown(payload.newTag, payload.newGuildId),
      badgeUrl: guildTagBadgeUrl(payload.newGuildId, payload.newBadge)
        ?? guildTagBadgeUrl(payload.oldGuildId, payload.oldBadge),
      isOwnGuild: payload.isOwnGuild,
    });
  });

  logger.success('Logs', 'Écouteur de logs avancés enregistré');
}
