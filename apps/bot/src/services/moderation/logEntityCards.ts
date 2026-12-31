/**
 * Boutons « Rôle », « Salon », « Emoji » des logs, et la fiche qu'ils ouvrent.
 *
 * Les fiches sont celles de `/role info`, `/channel info` et `/emojis info`.
 * Le bouton garde l'identifiant `logcard:<type>:<id>` : les logs déjà postés restent valides.
 */
import { EmbedBuilder, type Guild, type User } from 'discord.js';

import { type BotLocale } from '../../utils/i18n.js';

export type EntityKind = 'role' | 'channel' | 'emoji';

/** Qui demande la fiche : elle le nomme, et en montre plus à qui gère les rôles. */
export interface LogCardReader {
  user: User;
  locale: BotLocale;
  isMod: boolean;
}

/**
 * Fiche d'une entité, ou `null` si elle n'existe plus (ou si c'est un fil, que
 * `/channel info` ne détaille pas). Réutilise l'affichage des commandes
 * `/role info`, `/channel info` et `/emojis info` : importées à l'appel pour ne
 * pas lier les journaux au chargement des commandes.
 */
export async function renderLogEntityCard({ user, locale, isMod }: LogCardReader, guild: Guild, kind: EntityKind, id: string): Promise<EmbedBuilder | null> {
  if (kind === 'role') {
    const role = guild.roles.cache.get(id);
    if (!role) return null;
    const { buildRoleInfoEmbed } = await import('./roleInfoCard.js');
    return buildRoleInfoEmbed(guild, role, user, locale, isMod);
  }
  if (kind === 'channel') {
    const channel = guild.channels.cache.get(id);
    if (!channel || channel.isThread()) return null;
    const { buildChannelInfoEmbed } = await import('./channelInfoCard.js');
    return buildChannelInfoEmbed(guild, channel, user, locale);
  }
  const emoji = guild.emojis.cache.get(id);
  if (!emoji) return null;
  const { buildEmojiInfoEmbed } = await import('../../commands/moderation/emojis.js');
  return buildEmojiInfoEmbed(guild, emoji, user, locale);
}
