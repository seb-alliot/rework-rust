import { refusalLevel } from '../../utils/errors.js';
import type { ReactionRoleMenu } from '@prisma/client';
import { Client, EmbedBuilder, ButtonBuilder, ActionRowBuilder, RESTJSONErrorCodes, type HexColorString, type Guild } from 'discord.js';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';
import { resolveEmojiShortcodes } from '../../utils/emojis.js';
import { resolveGuildLocale, type BotLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';
import {
  buttonLabelWithCount,
  normalizeMenuMode,
  resolveButtonMode,
  type ReactionRoleButtonMode,
  type ReactionRoleMenuMode,
} from '@kotbo/contracts';
import { DISCORD_BUTTON_STYLES, parseDiscordButtonStyle, type DiscordButtonStyle } from '@kotbo/shared';
import { toDiscordButtonStyle } from '../../utils/discordButtonStyle.js';
import { getBotRoleAccess } from '../../utils/botRoleAccess.js';

// Discord n'accepte que 5 lignes de 5 boutons par message : au-delà, c'est le
// message entier qu'il refuse, et le panneau ne partirait jamais.
const MAX_REACTION_ROLE_BUTTONS = 25;

export { buttonLabelWithCount, normalizeMenuMode };
export type { ReactionRoleButtonMode, ReactionRoleMenuMode };

export const REACTION_ROLE_BUTTON_STYLES = DISCORD_BUTTON_STYLES;

export type ReactionRoleButtonStyle = DiscordButtonStyle;

type ReactionRoleOption = {
  emoji?: string;
  label: string;
  roleId: string;
  mode?: ReactionRoleButtonMode | null;
  style?: ReactionRoleButtonStyle | null;
};

/** La couleur écrite sur un bouton, ou `null` s'il garde la couleur par défaut. */
export function parseButtonStyle(value: unknown): ReactionRoleButtonStyle | null {
  return parseDiscordButtonStyle(value);
}

export function normalizeButtonStyle(
  value: unknown,
  fallback: ReactionRoleButtonStyle = 'secondary',
): ReactionRoleButtonStyle {
  return parseButtonStyle(value) ?? fallback;
}

/** Réglages d'un nouveau menu ; seuls le salon, le titre et les boutons sont requis. */
export type NewReactionRoleMenu = {
  channelId: string;
  title: string;
  options: ReactionRoleOption[];
  buttonMode?: ReactionRoleMenuMode;
  /** Texte sous le titre ; absent, le bot explique ce que font les boutons. */
  description?: string | null;
  showCounts?: boolean;
  /** Couleur de la barre de l'embed ; absente, le bleu Discord. */
  embedColor?: string | null;
};

/**
 * Annonce dans l'embed ce que font réellement les boutons : promettre un retrait
 * là où le rôle ne part plus ferait cliquer les membres pour rien.
 */
function describeMenuModes(
  options: ReactionRoleOption[],
  menuMode: ReactionRoleMenuMode,
  locale: BotLocale,
): string {
  if (menuMode === 'exclusive') return m.panel_reactionroles_description_exclusive({}, { locale });
  const modes = new Set(options.map((option) => resolveButtonMode(option.mode, menuMode)));

  if (modes.size > 1) return m.panel_reactionroles_description_mixed({}, { locale });
  if (modes.has('add_only')) return m.panel_reactionroles_description_add_only({}, { locale });
  return m.panel_reactionroles_description({}, { locale });
}

/** Couleur de la barre de l'embed quand le staff n'en choisit pas. */
const DEFAULT_EMBED_COLOR: HexColorString = '#5865F2';

/** Le texte saisi par le staff, sinon celui qui explique ce que font les boutons. */
export function menuDescription(
  custom: string | null,
  options: ReactionRoleOption[],
  menuMode: ReactionRoleMenuMode,
  locale: BotLocale,
): string {
  return custom || describeMenuModes(options, menuMode, locale);
}

/** Erreur Discord qui dit que le message (ou son salon) n'existe plus. */
function isGoneError(err: unknown): boolean {
  const code = (err as { code?: number })?.code;
  return code === RESTJSONErrorCodes.UnknownMessage || code === RESTJSONErrorCodes.UnknownChannel;
}

/**
 * Embed et boutons d'un menu. Une `copy` (fil de bienvenue) n'est pas le message
 * suivi en base : ses boutons portent l'identifiant du menu pour que le clic le
 * retrouve, et elle n'affiche pas de nombres, que rien ne mettrait à jour.
 */
export function buildMenuMessage(
  guild: Guild,
  menu: Pick<ReactionRoleMenu, 'id' | 'title' | 'description' | 'embedColor' | 'showCounts' | 'buttonMode' | 'options'>,
  locale: BotLocale,
  { copy = false } = {},
): { embed: EmbedBuilder; rows: ActionRowBuilder<ButtonBuilder>[] } {
  const options = Array.isArray(menu.options) ? menu.options as ReactionRoleOption[] : [];
  const menuMode = normalizeMenuMode(menu.buttonMode);

  const embed = new EmbedBuilder()
    .setTitle(resolveEmojiShortcodes(menu.title))
    .setDescription(resolveEmojiShortcodes(menuDescription(menu.description, options, menuMode, locale)))
    .setColor((menu.embedColor ?? DEFAULT_EMBED_COLOR) as HexColorString);

  const buttons = options.slice(0, MAX_REACTION_ROLE_BUTTONS).map((opt, i) => {
    // Le nombre affiché est celui des membres qui ont le rôle, pas des clics :
    // basculer dix fois ne le gonfle pas.
    const label = menu.showCounts && !copy
      ? buttonLabelWithCount(opt.label, guild.roles.cache.get(opt.roleId)?.members.size)
      : opt.label;
    // L'index suit le bouton dans son identifiant : deux boutons peuvent
    // viser le même rôle avec des modes différents, et Discord refuse deux
    // identifiants identiques dans un même message.
    const button = new ButtonBuilder()
      .setCustomId(`role_toggle:${opt.roleId}:${i}${copy ? `:${menu.id}` : ''}`)
      .setLabel(label)
      .setStyle(toDiscordButtonStyle(normalizeButtonStyle(opt.style)));
    if (opt.emoji) button.setEmoji(opt.emoji);
    return button;
  });

  const rows: ActionRowBuilder<ButtonBuilder>[] = [];
  for (let i = 0; i < buttons.length; i += 5) {
    rows.push(new ActionRowBuilder<ButtonBuilder>().addComponents(buttons.slice(i, i + 5)));
  }
  return { embed, rows };
}

/**
 * Envoie ou met à jour le message d'un menu de rôles.
 *
 * Un nouveau message ne part que si l'ancien a vraiment disparu, et seulement
 * quand `repost` le permet : la mise à jour des nombres passe `false`, sinon
 * un panneau effacé par le staff reviendrait au premier rôle qui bouge. Une
 * modification refusée est consignée, pas doublée d'un second panneau.
 */
export async function sendOrUpdateMenuMessage(client: Client, menuId: string, { repost = true } = {}) {
  try {
    const menu = await prisma.reactionRoleMenu.findUnique({
      where: { id: menuId },
    });
    if (!menu) return;

    const discordGuild = client.guilds.cache.get(menu.guildId) || await client.guilds.fetch(menu.guildId).catch(() => null);
    if (!discordGuild) return;

    // Le salon d'un menu déplacé n'est pas forcément en cache : sans ce repli,
    // le panneau ne repartirait jamais dans son nouveau salon.
    const channel = discordGuild.channels.cache.get(menu.channelId)
      || await discordGuild.channels.fetch(menu.channelId).catch(() => null);
    if (!channel?.isTextBased()) return;

    const { embed, rows } = buildMenuMessage(discordGuild, menu, await resolveGuildLocale(menu.guildId, discordGuild.preferredLocale));

    // Une lecture refusée pour une autre raison qu'une suppression remonte au
    // `catch` : rien ne prouve que le panneau a disparu.
    const existingMsg = menu.messageId
      ? await channel.messages.fetch(menu.messageId).catch((err: unknown) => {
        if (isGoneError(err)) return null;
        throw err;
      })
      : null;

    if (existingMsg) {
      await existingMsg.edit({ embeds: [embed], components: rows });
      return;
    }
    if (!repost) return;

    const messageSent = await channel.send({ embeds: [embed], components: rows });
    await prisma.reactionRoleMenu.update({
      where: { id: menuId },
      data: { messageId: messageSent.id },
    });
  } catch (err) {
    logger[refusalLevel(err)]('ReactionRoleService', `Erreur lors de l'envoi/mise à jour du menu ${menuId}:`, err);
  }
}

/** Ce que le bot peut attribuer : vit dans `utils/botRoleAccess`, la clôture des saisons s'en sert aussi. */
export { getBotRoleAccess };
