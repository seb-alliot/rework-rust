import { resolveTicketRoles, roleMentions, ticketAccessRoleIds, type TicketRoleRef } from './ticketRoles.js';
import { ticketTypeLook } from './ticketTypeLook.js';
import type { Guild as GuildConfig, Ticket, TicketMacro } from '@prisma/client';
import type { ColorResolvable, GuildTextBasedChannel, MessageMentionOptions, OverwriteResolvable } from 'discord.js';
import { type Client, type APIInteractionGuildMember, TextChannel, ChannelType, PermissionFlagsBits, PermissionsBitField, EmbedBuilder, ActionRowBuilder, ButtonBuilder, ButtonStyle, StringSelectMenuBuilder, MessageFlags, ContainerBuilder, TextDisplayBuilder, SeparatorBuilder, SeparatorSpacingSize, type Guild, type GuildMember, type ThreadChannel, Message, ComponentType } from 'discord.js';
import { kotboEventBus } from '@kotbo/core';
import { formatSupportHours, outOfHoursNotice } from './ticketSupportHours.js';
import { RESET_AUTOMATIONS } from './ticketCloseRequestService.js';
import { normalizeApprovalsRequired } from './ticketHelpdesk.js';
import { clipText, FALLBACK_EMOJI, panelDescriptionRoom, panelMediaUrl, panelTypes, publishTicketPanel, sendPanelMessage } from './ticketPanelPublish.js';
import { ticketGuildChannelId } from './ticketGuildChannel.js';
import { ensureBotCanPost } from '../../utils/channelAccess.js';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';
import { resolveLogChannel } from '../../utils/logChannel.js';
import { broadcastDashboardStateChange } from '../../api/shared/sharding.js';
import { COLORS, COLORS_RAW, errorEmbed, v2 } from '../../utils/embeds.js';
import { componentEmoji, resolveEmojiShortcodes } from '../../utils/emojis.js';
import { tellRustBot } from '../core/askRustBot.js';
import { embedToV2 } from '../../utils/patchV2.js';
import { type BotLocale, resolveGuildLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';
import {
  applyMacroActions,
  getStaffSignature,
  markMacroUsed,
  renderMacroContent,
  sendAutoMacros,
  withSignature,
} from './ticketMacroService.js';
import { resolveDeletionLock } from './ticketLifecycleService.js';
import { UserFacingError } from '../../utils/userFacingError.js';
import { guardTicketCapacity, TicketCapacityError } from './ticketCapacity.js';

function ticketLocale(client: Client, guildId: string): Promise<BotLocale> {
  return resolveGuildLocale(guildId, client.guilds?.cache.get(guildId)?.preferredLocale).catch(() => 'fr');
}

function capacityLimitLabel(limit: TicketCapacityError['limit'], locale: BotLocale): string {
  switch (limit) {
    case 'GUILD_CHANNELS': return m.y3_ticket_capacity_guild({}, { locale });
    case 'CATEGORY_CHANNELS': return m.y3_ticket_capacity_category({}, { locale });
    case 'ACTIVE_THREADS': return m.y3_ticket_capacity_threads({}, { locale });
  }
}

/** Question d'un formulaire de ticket, telle que relue du JSON de configuration (non validee). */
export type TicketFormField = {
  id: string;
  label: string;
  style?: string;
  required?: boolean;
  placeholder?: string;
  choices?: string[];
  /** Question posée seulement si la réponse à `fieldId` (menu ou boutons plus haut) est l'une de `equals`. */
  showIf?: { fieldId: string; equals: string[] } | null;
  // Les questions personnalisees ecrivent `maxLength`, les champs d'un type `max_length`.
  maxLength?: number;
  minLength?: number;
  max_length?: number;
  min_length?: number;
};

export type TicketPanelTypeConfig = {
  id: string;
  label: string;
  description?: string | null;
  emoji?: string | null;
  categoryId?: string | null;
  staffRoleId?: string | null;
  buttonStyle?: 'PRIMARY' | 'SECONDARY' | 'SUCCESS' | 'DANGER';
  // Rôles du type : voir `ticketRoles.ts`.
  staffRoleIds?: string[];
  supervisorRoleIds?: string[];
  pingRoleIds?: string[];
  openerRoleIds?: string[];
  // Message d'accueil propre au type ; vide = celui du serveur.
  welcomeTitle?: string | null;
  welcomeDesc?: string | null;
  // Apparence propre au type : voir `ticketTypeLook.ts`.
  embedColor?: string | null;
  embedThumbnail?: string | null;
  embedImage?: string | null;
  embedFooter?: string | null;
  // Panneau d'ouverture réservé à ce type, en plus du panneau général.
  panelChannelId?: string | null;
  panelTitle?: string | null;
  panelDesc?: string | null;
  mode?: 'CHANNEL' | 'DM' | 'THREAD' | null;
  anonymous?: boolean;
  staffServerRelay?: boolean;
  // Tickets internes : le salon du ticket est créé sur le serveur staff lié
  staffServerChannel?: boolean;
  staffServerCategoryId?: string | null;
  // Tri-etat : `null` signifie « suivre la configuration du serveur ».
  lockUntilClaim?: boolean | null;
  requireApproval?: boolean | null;
  fields?: TicketFormField[] | null;
  // Absents = suivre la configuration du serveur.
  formEnabled?: unknown;
  formCustomFields?: unknown;
  // Surcharges de quota, meme convention tri-etat que ci-dessus.
  quotaOpenMax?: number | null;
  quotaCooldownMinutes?: number | null;
  quotaPeriodMax?: number | null;
  quotaReopenMax?: number | null;
};

/** Lit un reglage tri-etat d'un type de ticket : `null` = herite du serveur. */
function inheritedFlag(value: unknown): boolean | null {
  if (value === true) return true;
  if (value === false) return false;
  return null;
}

/** Meme convention que `inheritedFlag`, pour les surcharges numeriques. */
function inheritedNumber(value: unknown): number | null {
  if (typeof value !== 'number' || !Number.isFinite(value)) return null;
  const rounded = Math.floor(value);
  return rounded >= 1 ? rounded : null;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

const text = (value: unknown): string | null => (typeof value === 'string' && value.trim() ? value.trim() : null);

function normalizeTicketPanelTypes(rawTypes: unknown, fallback: {
  label: string;
  description: string;
  categoryId: string | null;
  staffRoleId: string | null;
  buttonStyle?: TicketPanelTypeConfig['buttonStyle'];
  emoji?: string | null;
}): TicketPanelTypeConfig[] {
  if (Array.isArray(rawTypes) && rawTypes.length > 0) {
    return rawTypes
      .filter(isRecord)
      .map((item, index) => {
        const buttonStyle: TicketPanelTypeConfig['buttonStyle'] = item.buttonStyle === 'SECONDARY' || item.buttonStyle === 'SUCCESS' || item.buttonStyle === 'DANGER'
          ? item.buttonStyle
          : 'PRIMARY';

        const mode = item.mode === 'CHANNEL' || item.mode === 'DM' || item.mode === 'THREAD'
          ? item.mode as 'CHANNEL' | 'DM' | 'THREAD'
          : null;

        return {
          id: typeof item.id === 'string' && item.id.trim() ? item.id.trim() : `ticket-type-${index + 1}`,
          label: typeof item.label === 'string' && item.label.trim() ? item.label.trim().slice(0, 80) : `Ticket ${index + 1}`,
          description: typeof item.description === 'string' ? item.description.trim().slice(0, 200) : null,
          emoji: typeof item.emoji === 'string' ? item.emoji.trim().slice(0, 64) : null,
          categoryId: typeof item.categoryId === 'string' && item.categoryId.trim() ? item.categoryId.trim() : null,
          staffRoleId: typeof item.staffRoleId === 'string' && item.staffRoleId.trim() ? item.staffRoleId.trim() : null,
          buttonStyle,
          welcomeTitle: text(item.welcomeTitle),
          welcomeDesc: text(item.welcomeDesc),
          ...ticketTypeLook(item),
          panelChannelId: text(item.panelChannelId),
          panelTitle: text(item.panelTitle),
          panelDesc: text(item.panelDesc),
          mode,
          anonymous: item.anonymous === true,
          staffServerRelay: item.staffServerRelay === true,
          staffServerChannel: item.staffServerChannel === true,
          staffServerCategoryId: typeof item.staffServerCategoryId === 'string' && item.staffServerCategoryId.trim() ? item.staffServerCategoryId.trim() : null,
          lockUntilClaim: inheritedFlag(item.lockUntilClaim),
          requireApproval: inheritedFlag(item.requireApproval),
          fields: Array.isArray(item.fields) ? item.fields : null,
          formEnabled: typeof item.formEnabled === 'boolean' ? item.formEnabled : undefined,
          formCustomFields: Array.isArray(item.formCustomFields) && item.formCustomFields.length > 0 ? item.formCustomFields : undefined,
          quotaOpenMax: inheritedNumber(item.quotaOpenMax),
          quotaCooldownMinutes: inheritedNumber(item.quotaCooldownMinutes),
          quotaPeriodMax: inheritedNumber(item.quotaPeriodMax),
          quotaReopenMax: inheritedNumber(item.quotaReopenMax),
        };
      })
      .filter((item) => item.label.length > 0);
  }

  return [{
    id: 'legacy',
    label: fallback.label,
    description: fallback.description,
    emoji: fallback.emoji ?? '📩',
    categoryId: fallback.categoryId,
    staffRoleId: fallback.staffRoleId,
    buttonStyle: fallback.buttonStyle ?? 'PRIMARY',
    lockUntilClaim: null,
    requireApproval: null,
    fields: null,
  }];
}

/**
 * Verrouillage jusqu'a la prise en charge et validation prealable se reglent
 * pour tout le serveur, et un type de ticket peut trancher differemment. Le
 * reglage du type ne compte que s'il a ete decide (`true`/`false`) : laisse a
 * « heriter », il rend la main a la configuration du serveur.
 */
export function resolveLockUntilClaim(ticketType: TicketPanelTypeConfig, guildConfig: Record<string, unknown>): boolean {
  if (ticketType.lockUntilClaim !== null && ticketType.lockUntilClaim !== undefined) return ticketType.lockUntilClaim;
  return guildConfig.ticketLockUntilClaim === true;
}

export function resolveRequireApproval(ticketType: TicketPanelTypeConfig, guildConfig: Record<string, unknown>): boolean {
  if (ticketType.requireApproval !== null && ticketType.requireApproval !== undefined) return ticketType.requireApproval;
  return guildConfig.ticketApprovalEnabled === true;
}

/** Types de ticket du serveur, avec le type par défaut quand aucun n'est configuré. */
export function listTicketPanelTypes(guildConfig: Record<string, unknown>, locale: BotLocale = 'fr'): TicketPanelTypeConfig[] {
  const asText = (value: unknown, fallback: string) => (typeof value === 'string' && value ? value : fallback);
  const asId = (value: unknown) => (typeof value === 'string' ? value : null);

  return normalizeTicketPanelTypes(guildConfig.ticketTypes, {
    label: asText(guildConfig.ticketEmbedButtonText, m.y3_ticket_open_ticket({}, { locale })),
    description: asText(guildConfig.ticketEmbedDesc, m.y3_ticket_default_type_desc({}, { locale })),
    categoryId: asId(guildConfig.ticketCategoryId),
    staffRoleId: asId(guildConfig.ticketStaffRoleId),
    emoji: '📩',
    buttonStyle: 'PRIMARY',
  });
}

export function resolveTicketPanelType(guildConfig: Record<string, unknown>, typeId?: string | null, locale: BotLocale = 'fr'): TicketPanelTypeConfig {
  const ticketTypes = listTicketPanelTypes(guildConfig, locale);

  if (!typeId) {
    return ticketTypes[0];
  }

  return ticketTypes.find((type) => type.id === typeId) ?? ticketTypes[0];
}

function resolveButtonStyle(style?: TicketPanelTypeConfig['buttonStyle']): ButtonStyle {
  switch (style) {
    case 'SECONDARY': return ButtonStyle.Secondary;
    case 'SUCCESS': return ButtonStyle.Success;
    case 'DANGER': return ButtonStyle.Danger;
    default: return ButtonStyle.Primary;
  }
}

/**
 * Rebuilds the welcome message's V2 container with an updated status line.
 * The welcome message is Components V2 only (no embeds), so status updates
 * (claim/close/reopen) must edit the container directly instead of touching
 * a non-existent `.embeds[0]`.
 */
function buildTicketStatusContainer(
  ticket: { id: string; ticketTypeLabel?: string | null },
  bodyText: string,
  color: number,
  locale: BotLocale,
): ContainerBuilder {
  return new ContainerBuilder()
    .setAccentColor(color)
    .addTextDisplayComponents(new TextDisplayBuilder().setContent(m.y3_ticket_status_title({ type: ticket.ticketTypeLabel || 'Ticket' }, { locale })))
    // La description seule peut remplir les 4000 caractères admis pour tout le message.
    .addTextDisplayComponents(new TextDisplayBuilder().setContent(clipText(bodyText, 3800)))
    .addSeparatorComponents(new SeparatorBuilder().setDivider(false).setSpacing(SeparatorSpacingSize.Small))
    .addTextDisplayComponents(new TextDisplayBuilder().setContent(`-# Kotbo · Ticket ID: ${ticket.id}`));
}

/**
 * Checks if a member has permission to moderate/manage tickets.
 */
export function canManageTicket(member: GuildMember | APIInteractionGuildMember | null | undefined, guildConfig: Record<string, unknown>, ticket?: TicketRoleRef | null): boolean {
  if (!member) return false;

  const permissionBits = (member as GuildMember | APIInteractionGuildMember).permissions;
  const permissions = typeof permissionBits === 'string'
    ? new PermissionsBitField(BigInt(permissionBits))
    : new PermissionsBitField(permissionBits ?? 0n);
  if (permissions.has(PermissionFlagsBits.Administrator)) return true;

  const guildMemberRoles = (member as GuildMember).roles as { cache?: Map<string, unknown> } | undefined;
  const roleIds = guildMemberRoles?.cache
    ? Array.from(guildMemberRoles.cache.keys())
    : Array.isArray((member as APIInteractionGuildMember).roles)
      ? (member as APIInteractionGuildMember).roles
      : [];

  return ticketAccessRoleIds(guildConfig, ticket ?? {}).some((id) => roleIds.includes(id));
}

// ─── Blacklist d'ouverture ────────────────────────────────────────────────────

export type TicketBlacklistEntry = {
  reason: string | null;
  expiresAt: Date | null;
  /**
   * La blacklist ferme la creation de nouveaux tickets. Ce drapeau decide si
   * elle ferme aussi la reouverture d'un dossier deja traite : un membre exclu
   * peut avoir un litige en cours qu'on ne veut pas enterrer avec lui.
   */
  allowReopen: boolean;
};

/**
 * Renvoie l'entree de blacklist qui bloque encore ce membre, ou `null`.
 *
 * Une entree arrivee a echeance est supprimee au passage plutot que filtree a
 * chaque lecture : sans cela, la liste affichee au staff se remplirait de
 * sanctions eteintes qu'il faudrait nettoyer a la main.
 */
export async function findActiveTicketBlacklist(guildId: string, userId: string): Promise<TicketBlacklistEntry | null> {
  const entry = await prisma.ticketBlacklist.findUnique({
    where: { guildId_userId: { guildId, userId } },
    select: { id: true, reason: true, expiresAt: true, allowReopen: true },
  }).catch(() => null);
  if (!entry) return null;

  if (entry.expiresAt && entry.expiresAt.getTime() <= Date.now()) {
    await prisma.ticketBlacklist.delete({ where: { id: entry.id } }).catch(() => null);
    return null;
  }

  return { reason: entry.reason, expiresAt: entry.expiresAt, allowReopen: entry.allowReopen };
}

// ─── Verrouillage jusqu'a la prise en charge ─────────────────────────────────

/**
 * Ouvre ou ferme l'ecriture dans le salon d'un ticket sans toucher a sa
 * visibilite : l'auteur et le staff continuent de tout voir, personne ne peut
 * ecrire tant que le ticket n'est pas pris en charge.
 */
export async function applyTicketLockState(
  client: Client,
  ticket: { channelId: string | null; threadId: string | null; mode: string; userId: string; staffRoleId: string | null; ticketTypeId?: string | null },
  guildConfig: Record<string, unknown>,
  locked: boolean,
): Promise<void> {
  const channelId = ticket.channelId || ticket.threadId;
  if (!channelId) return;

  const channel = client.channels.cache.get(channelId) || await client.channels.fetch(channelId).catch(() => null);
  if (!channel) return;

  // Un fil n'a pas d'overwrites propres : Discord expose le verrou directement.
  if (channel.isThread()) {
    const thread = channel as ThreadChannel;
    const locale = await resolveGuildLocale(thread.guildId, thread.guild?.preferredLocale).catch(() => 'fr' as const);
    await thread.setLocked(locked, locked ? m.y3_ticket_lock_wait_reason({}, { locale }) : m.y3_ticket_claimed_reason({}, { locale })).catch(() => null);
    return;
  }

  if (!(channel instanceof TextChannel)) return;

  const targets = [ticket.userId, ...ticketAccessRoleIds(guildConfig, ticket)];

  // `true` et non `null` au deverrouillage : c'est ce que pose la creation du
  // salon. Rendre le droit a l'heritage laisserait la categorie decider.
  for (const targetId of new Set(targets)) {
    await channel.permissionOverwrites.edit(targetId, { SendMessages: !locked }).catch(() => null);
  }
}

/**
 * Sends the ticket opening embed in the configured channel using V2 components.
 * Buttons or dropdown are embedded directly inside the container.
 */
/**
 * Textes que le bot compose lui-meme quand l'admin n'en a pas ecrit. Exposes
 * plutot qu'ecrits deux fois : la mise en route les depose dans la
 * configuration pour qu'ils soient visibles et modifiables, et l'envoi s'en
 * sert quand le champ est reste vide.
 *
 * Les jetons `{user}`, `{type_label}` et compagnie traversent la traduction
 * tels quels, ils sont remplaces au moment de l'envoi.
 */
function ticketDefaultTexts(locale: BotLocale) {
  return {
    ticketEmbedTitle: m.ticket_default_panel_title({}, { locale }),
    ticketEmbedDesc: m.ticket_default_panel_desc({}, { locale }),
    ticketEmbedButtonText: m.ticket_default_panel_button({}, { locale }),
    ticketWelcomeTitle: m.ticket_default_welcome_title({ type_label: '{type_label}' }, { locale }),
    ticketWelcomeDesc: m.ticket_default_welcome_desc(
      { user: '{user}', staff_mention: '{staff_mention}', description: '{description}' },
      { locale },
    ),
    ticketWelcomeFooter: m.ticket_default_welcome_footer({ ticket_id: '{ticket_id}' }, { locale }),
    ticketInactivityMessage: m.ticket_default_inactivity({ user: '{user}' }, { locale }),
  };
}

/** Couleur enregistrée, ou celle par défaut quand elle est illisible. */
function panelColor(hex: string): number {
  const digits = /^#?([0-9a-f]{6})$/i.exec(hex.trim())?.[1];
  return digits ? parseInt(digits, 16) : COLORS_RAW.primary;
}

export async function sendTicketSetupEmbed(client: Client, guildId: string, typeId?: string): Promise<void> {
  const guildConfig = await prisma.guild.findUnique({ where: { id: guildId } });
  const ownType = typeId && guildConfig
    ? listTicketPanelTypes(guildConfig as unknown as Record<string, unknown>).find((type) => type.id === typeId)
    : undefined;
  if (typeId && !ownType?.panelChannelId) {
    throw new UserFacingError("Choisis le salon du panneau de ce type et enregistre avant de l'envoyer.");
  }
  const panelChannelId = ownType?.panelChannelId ?? guildConfig?.ticketChannelId;
  if (!guildConfig || !panelChannelId) {
    throw new UserFacingError("Le salon d'embed des tickets n'est pas configuré.");
  }

  // Repli sur un appel REST : le cache peut ne pas porter un salon cree a
  // l'instant, et l'absence du cache ne veut pas dire que le salon n'existe pas.
  //
  // Tout salon de serveur ou l'on peut ecrire convient, y compris un salon
  // d'annonces : c'est un choix legitime pour un panneau, et la mise en route
  // accepte deja d'en reprendre un.
  const channel = client.channels.cache.get(panelChannelId)
    ?? await client.channels.fetch(panelChannelId).catch(() => null);
  // Le salon doit être sur ce serveur : l'identifiant vient du formulaire.
  if (!channel || !channel.isTextBased() || channel.isDMBased() || channel.guildId !== guildId) {
    throw new UserFacingError("Le salon d'embed des tickets est introuvable ou n'est pas un salon textuel.");
  }

  const colorHex = ownType?.embedColor || guildConfig.ticketEmbedColor || '#5865F2';
  const color = panelColor(colorHex);

  // Un texte ecrit par l'admin est republie tel quel, sans traduction : il lui
  // appartient. La langue du serveur ne sert qu'aux textes que le bot compose
  // lui-meme, defauts compris.
  const discordGuild = client.guilds.cache.get(guildId);
  const locale = await resolveGuildLocale(guildId, discordGuild?.preferredLocale ?? null);

  // Le salon du panneau vient du service de tickets, pas de la mise en place :
  // sur un serveur ferme a @everyone, le bot peut ne pas y avoir acces.
  if (channel.guild) await ensureBotCanPost(channel.guild, channel, m.y3_ticket_panel_access_reason({}, { locale }));

  // Un champ vide veut dire « le texte par defaut », compose ici dans la langue
  // du serveur : le figer en base le laisserait dans la langue du jour ou la
  // configuration est nee.
  const defaults = ticketDefaultTexts(locale);
  const panelTitle = guildConfig.ticketEmbedTitle?.trim() || defaults.ticketEmbedTitle;
  const panelDesc = guildConfig.ticketEmbedDesc?.trim() || defaults.ticketEmbedDesc;
  const panelButton = guildConfig.ticketEmbedButtonText?.trim() || defaults.ticketEmbedButtonText;

  const ticketTypes = ownType ? [ownType] : panelTypes(normalizeTicketPanelTypes(guildConfig.ticketTypes, {
    label: panelButton,
    description: panelDesc,
    categoryId: guildConfig.ticketCategoryId ?? null,
    staffRoleId: guildConfig.ticketStaffRoleId ?? null,
    emoji: '📩',
    buttonStyle: 'PRIMARY',
  }));

  const title = clipText(resolveEmojiShortcodes(ownType ? ownType.panelTitle || ownType.label : panelTitle), 256);
  let desc = resolveEmojiShortcodes(ownType ? ownType.panelDesc || ownType.description || panelDesc : panelDesc);
  if (!ownType && ticketTypes.length > 0 && guildConfig.ticketPanelShowTypes !== false) {
    desc += `\n\n${m.panel_tickets_types_heading({}, { locale })}\n`;
    ticketTypes.forEach(t => {
      desc += `${resolveEmojiShortcodes(t.emoji) || FALLBACK_EMOJI} **${t.label}**${t.description ? ` - ${t.description}` : ''}\n`;
    });
  }

  // Les horaires gardent leur place même quand la description est longue.
  const hours = formatSupportHours(guildConfig, locale);
  const hoursBlock = hours ? `\n\n${hours}` : '';
  const panelFooter = ownType?.embedFooter || guildConfig.ticketEmbedFooter;
  const footerText = panelFooter
    ? clipText(resolveEmojiShortcodes(panelFooter), 2048)
    : m.panel_tickets_default_footer({}, { locale });
  const authorName = clipText(resolveEmojiShortcodes(guildConfig.ticketEmbedAuthorName), 256);
  const descRoom = panelDescriptionRoom([title, authorName, footerText, hoursBlock]);
  const embed = new EmbedBuilder()
    .setTitle(title)
    .setDescription(`${clipText(desc, descRoom)}${hoursBlock}`)
    .setFooter({ text: footerText })
    .setColor(color);

  const panelThumbnail = panelMediaUrl(ownType?.embedThumbnail || guildConfig.ticketEmbedThumbnail);
  const panelImage = panelMediaUrl(ownType?.embedImage || guildConfig.ticketEmbedImage);
  if (panelThumbnail) {
    embed.setThumbnail(panelThumbnail);
  }
  if (panelImage) {
    embed.setImage(panelImage);
  }
  if (authorName) {
    embed.setAuthor({
      name: authorName,
      iconURL: panelMediaUrl(guildConfig.ticketEmbedAuthorIcon) ?? undefined
    });
  }

  const container = embedToV2(embed);

  const embedType = guildConfig.ticketEmbedType || 'BUTTONS';

  if (embedType === 'DROPDOWN' && !ownType) {
    const selectMenu = new StringSelectMenuBuilder()
      .setCustomId('ticket:select_type')
      .setPlaceholder(m.panel_tickets_select_placeholder({}, { locale }))
      .addOptions(
        ticketTypes.map((type) => ({
          label: type.label.slice(0, 80),
          description: clipText(type.description ?? '', 100) || undefined,
          value: type.id,
          emoji: componentEmoji(type.emoji),
        }))
      );

    container.addActionRowComponents(
      new ActionRowBuilder<StringSelectMenuBuilder>().addComponents(selectMenu)
    );
  } else {
    const buttons = ticketTypes.map((type) => new ButtonBuilder()
      .setCustomId(`ticket:open_modal:${type.id}`)
      .setLabel(type.label.slice(0, 80))
      .setStyle(resolveButtonStyle(type.buttonStyle))
      .setEmoji(componentEmoji(type.emoji) ?? '📩'));

    for (let index = 0; index < buttons.length; index += 5) {
      container.addActionRowComponents(
        new ActionRowBuilder<ButtonBuilder>().addComponents(buttons.slice(index, index + 5))
      );
    }
  }

  // Accès à ses propres tickets clos, sur une ligne à part pour ne pas se
  // confondre avec les types d'ouverture : le panneau qui s'ouvre est éphémère,
  // personne d'autre ne voit l'historique du membre.
  if (guildConfig.ticketHistoryPanelEnabled && !ownType) {
    container.addActionRowComponents(
      new ActionRowBuilder<ButtonBuilder>().addComponents(
        new ButtonBuilder()
          .setCustomId('ticket:history')
          .setLabel(m.panel_tickets_history_button({}, { locale }))
          .setStyle(ButtonStyle.Secondary)
          .setEmoji('🗂️'),
      )
    );
  }

  const payload = v2(container);
  // Un panneau de type s'ajoute : il ne remplace pas ceux déjà publiés dans le salon.
  if (!ownType && channel instanceof TextChannel) {
    const typePanelIds = new Set(ticketTypes.filter((type) => type.panelChannelId === channel.id).map((type) => type.id));
    const removed = await publishTicketPanel(channel, payload, typePanelIds);
    if (removed > 0) logger.info('Ticket', `${removed} ancien(s) panneau(x) remplacé(s) dans #${channel.name} (${guildId})`);
  } else {
    await sendPanelMessage(channel, payload);
  }
  logger.success('Ticket', `Embed d'ouverture envoyé avec succès dans #${channel.name} (${guildId})`);
}

function buildTicketWelcomeContainer(
  guildConfig: GuildConfig,
  ticketType: TicketPanelTypeConfig,
  ticket: Pick<Ticket, 'id'>,
  user: { id: string; username: string },
  staffMention: string | null,
  reason: string,
  description: string,
  locale: BotLocale
): ContainerBuilder {
  const replaceTemplates = (str: string) => {
    if (!str) return '';
    return str
      .replace(/{user}/g, `<@${user.id}>`)
      .replace(/{username}/g, user.username)
      .replace(/{staff_mention}/g, staffMention || '')
      .replace(/{type_label}/g, ticketType.label || 'Ticket')
      .replace(/{ticket_id}/g, ticket.id)
      .replace(/{reason}/g, reason)
      .replace(/{description}/g, description);
  };

  // Les jetons `{user}`, `{type_label}` et compagnie traversent la traduction
  // tels quels : `replaceTemplates` les remplace juste apres.
  const defaults = ticketDefaultTexts(locale);
  const title = replaceTemplates(ticketType.welcomeTitle || guildConfig.ticketWelcomeTitle?.trim() || defaults.ticketWelcomeTitle);
  const desc = replaceTemplates(ticketType.welcomeDesc || guildConfig.ticketWelcomeDesc?.trim() || defaults.ticketWelcomeDesc);
  const footerText = replaceTemplates(ticketType.embedFooter || guildConfig.ticketWelcomeFooter?.trim() || defaults.ticketWelcomeFooter);
  
  const welcomeColorHex = ticketType.embedColor || guildConfig.ticketWelcomeColor || '#5865F2';
  const color = panelColor(welcomeColorHex);

  const notice = outOfHoursNotice(guildConfig, locale);
  const embed = new EmbedBuilder()
    .setTitle(title.substring(0, 256))
    .setDescription(notice ? `${desc.substring(0, 3998 - notice.length)}\n\n${notice}` : desc.substring(0, 4000))
    .setColor(color);

  if (footerText) {
    embed.setFooter({ text: footerText.substring(0, 2048) });
  }

  const thumbnail = panelMediaUrl(ticketType.embedThumbnail || guildConfig.ticketWelcomeThumbnail);
  if (thumbnail) {
    embed.setThumbnail(thumbnail);
  }

  const image = panelMediaUrl(ticketType.embedImage || guildConfig.ticketWelcomeImage);
  if (image) {
    embed.setImage(image);
  }

  return embedToV2(embed);
}

// ─── Macros ──────────────────────────────────────────────────────────────────

/**
 * Poste un message du staff dans un ticket : signature collee dessous, envoi a
 * son nom par webhook s'il l'a choisi, et tour de parole enregistre. Le suivi
 * des messages ignore bots et webhooks, comme pour la reponse du dashboard.
 */
async function postStaffMessage(params: {
  channel: { send: (options: { content: string; allowedMentions?: MessageMentionOptions }) => Promise<{ id: string }> };
  ticket: Ticket;
  staff: GuildMember;
  /** Texte deja rendu. */
  content: string;
  vars: Parameters<typeof renderMacroContent>[1];
  allowedMentions?: MessageMentionOptions;
  /** Profil d'equipe choisi : il remplace le nom et l'avatar du staff, et sa signature personnelle. */
  profile?: { name: string; avatarUrl: string | null };
}): Promise<string> {
  const settings = await getStaffSignature(params.ticket.guildId, params.staff.id);
  const signature = settings.content && !params.profile ? renderMacroContent(settings.content, params.vars) : null;
  const identity = params.profile
    ? { username: params.profile.name, avatarURL: params.profile.avatarUrl ?? undefined }
    : settings.sendAsMe
      ? { username: params.staff.displayName, avatarURL: params.staff.displayAvatarURL() }
      : null;

  let messageId = '';
  for (const part of withSignature(params.content, signature)) {
    const options = { content: part, allowedMentions: params.allowedMentions };
    const viaWebhook = identity ? await sendAsStaff(params.channel, identity, options) : null;
    const sent = viaWebhook ?? await params.channel.send(options);
    messageId ||= sent.id;
  }

  const now = new Date();
  await prisma.ticket.update({
    where: { id: params.ticket.id },
    data: { lastStaffMessageAt: now, ...(params.ticket.firstResponseAt ? {} : { firstResponseAt: now, firstResponderId: params.staff.id }) },
  }).catch(() => null);

  return messageId;
}

/**
 * Envoie au nom du staff via un webhook du salon (celui du parent pour un fil).
 * Null quand c'est impossible (permission, type de salon, pseudo refuse par
 * Discord) : l'appelant retombe alors sur un envoi par le bot.
 */
async function sendAsStaff(
  channel: unknown,
  identity: { username: string; avatarURL?: string },
  options: { content: string; allowedMentions?: MessageMentionOptions },
): Promise<{ id: string } | null> {
  const target = channel as GuildTextBasedChannel;
  const thread = target.isThread() ? target : null;
  const parent = thread ? thread.parent : target;
  if (!parent || !('fetchWebhooks' in parent)) return null;

  const me = parent.guild.members.me;
  if (!me?.permissionsIn(parent).has(PermissionFlagsBits.ManageWebhooks)) return null;

  // Discord ne rend le jeton que des webhooks crees par le bot : rien a stocker.
  const hooks = await parent.fetchWebhooks().catch(() => null);
  const hook = hooks?.find((h) => h.owner?.id === me.id && h.token !== null)
    ?? await parent.createWebhook({
      name: 'Kotbo · tickets',
      reason: m.y3_ticket_webhook_reason({}, { locale: await resolveGuildLocale(parent.guild.id, parent.guild.preferredLocale) }),
    }).catch(() => null);
  if (!hook?.token) return null;

  return hook.send({
    ...options,
    username: identity.username.slice(0, 80),
    avatarURL: identity.avatarURL,
    ...(thread ? { threadId: thread.id } : {}),
  }).catch(() => null);
}

/**
 * Poste une macro dans le salon d'un ticket, applique ses actions puis le
 * ferme si elle le demande.
 *
 * Le selecteur du staff et l'outil MCP `send_ticket_macro` passent tous deux
 * par ici : une macro doit produire le meme effet quel que soit qui la lance.
 */
export async function postMacroInTicket(params: {
  client: Client;
  guild: Guild;
  macro: TicketMacro;
  ticket: Ticket;
  channel: { send: (options: { content: string }) => Promise<{ id: string }> };
  actor: { id: string; username: string };
  staffTag: string;
  /** Staff qui envoie : sa signature et son choix d'expediteur s'appliquent. Absent pour le MCP. */
  staff?: GuildMember;
}): Promise<{ content: string; messageId: string; applied: string[]; closed: boolean }> {
  const { client, guild, macro, ticket, actor } = params;

  const vars = { ticket, staffTag: params.staffTag, guildName: guild.name };
  const content = renderMacroContent(macro.content, vars);
  const messageId = params.staff
    ? await postStaffMessage({ channel: params.channel, ticket, staff: params.staff, content, vars })
    : (await params.channel.send({ content })).id;
  await markMacroUsed(macro.id);

  const applied = await applyMacroActions({ client, guild, macro, ticket, actor });

  // La fermeture vient apres les autres actions : elles ont besoin d'un ticket
  // encore ouvert, et le message de confirmation doit pouvoir la mentionner.
  let closed = false;
  if (macro.closeTicket) {
    try {
      await closeTicket(client, ticket.id, actor.id, actor.username);
      const locale = await resolveGuildLocale(guild.id, guild.preferredLocale);
      applied.push(m.y3_ticket_macro_closed({}, { locale }));
      closed = true;
    } catch (err) {
      logger.error('TicketMacro', `Fermeture par macro impossible (${macro.id})`, err);
    }
  }

  return { content, messageId, applied, closed };
}

// ─── Panneau « Mes anciens tickets » ─────────────────────────────────────────

export type TicketWorkspaceParams = {
  guild: Guild;
  user: { id: string; username: string };
  ticketType: TicketPanelTypeConfig;
  guildConfig: GuildConfig;
  reason: string;
  description: string;
  locale: BotLocale;
  /**
   * Demande deja enregistree (validation prealable) : la ligne existe en base
   * au statut PENDING et doit etre completee, pas dupliquee.
   */
  existingTicketId?: string | null;
  /**
   * `false` quand l'appelant a besoin du salon tout de suite (entretien de
   * recrutement) : une limite Discord leve alors une erreur au lieu de mettre
   * le ticket en file d'attente.
   */
  queueWhenFull?: boolean;
};

type TicketWorkspaceResult = {
  ticketId: string;
  /** Message de confirmation destine a l'auteur du ticket. */
  userMessage: string;
  /** Le ticket attend une place : aucun salon ni fil n'existe encore. */
  queued?: boolean;
  /** Limite qui bloque le ticket, renseignee quand `queued` l'est. */
  queueScope?: string;
};

/**
 * Annonce l'ouverture sur le bus, une fois l'espace du ticket en place : un
 * abonne qui veut y ecrire doit trouver le salon deja cree.
 *
 * `channelId` reste nul quand la conversation ne vit pas dans un salon du
 * serveur du ticket - mode MP, ou salon heberge sur le serveur staff lie.
 * Annoncer un identifiant introuvable cote guilde ferait echouer les abonnes
 * qui le resolvent.
 */
/** Attribution automatique à l'ouverture, si le serveur l'a activée. Une panne ne doit jamais empêcher le ticket d'exister. */
async function autoAssign(client: Client, ticket: Ticket): Promise<void> {
  const { autoAssignTicket } = await import('./ticketAutoAssignService.js');
  await autoAssignTicket(client, ticket).catch((err: unknown) => logger.error('Ticket', `Attribution automatique impossible (${ticket.id})`, err));
}

/**
 * Le bot Rust donne la suite d'un ticket ouvert ici (MCP, automod des
 * tags) : réponses automatiques, première réponse de l'IA, questions du type.
 */
function handOverToRust(guildId: string, ticket: Ticket, asksQuestions: boolean): void {
  tellRustBot('tickets', 'ticket_opened', guildId, { ticketId: ticket.id, asksQuestions });
}

function publishTicketCreated(ticket: Ticket, channelId: string | null): void {
  kotboEventBus.publish('ticket:created', {
    guildId: ticket.guildId,
    ticketId: ticket.id,
    userId: ticket.userId,
    userTag: ticket.username,
    channelId,
    ticketTypeId: ticket.ticketTypeId,
    ticketTypeLabel: ticket.ticketTypeLabel,
    subject: ticket.reason,
    anonymous: ticket.isAnonymous,
    timestamp: Date.now(),
  });
  broadcastDashboardStateChange(ticket.guildId, 'tickets_updated');
}

const LIFECYCLE_EVENTS = {
  CLAIMED: 'ticket:claimed',
  REOPENED: 'ticket:reopened',
  DELETED: 'ticket:deleted',
  ARCHIVED: 'ticket:archived',
  UNCLAIMED: 'ticket:unclaimed',
  UPDATED: 'ticket:updated',
  TRANSFERRED: 'ticket:updated',
  RENAMED: 'ticket:updated',
} as const;

/** Relaie aux abonnés (webhooks sortants, workflows) les changements d'état que `logTicketEvent` journalise. */
function publishTicketLifecycle(action: string, ticket: Record<string, unknown>, actorId: string): void {
  const event = LIFECYCLE_EVENTS[action as keyof typeof LIFECYCLE_EVENTS];
  if (!event || typeof ticket.guildId !== 'string') return;
  const str = (v: unknown): string | null => (typeof v === 'string' ? v : null);
  kotboEventBus.publish(event, {
    guildId: ticket.guildId,
    ticketId: String(ticket.id),
    userId: str(ticket.userId) ?? '',
    userTag: str(ticket.username) ?? '',
    actorId,
    claimedById: str(ticket.claimedById),
    channelId: ticketGuildChannelId(ticket as unknown as Ticket),
    ticketTypeId: str(ticket.ticketTypeId),
    ticketTypeLabel: str(ticket.ticketTypeLabel),
    subject: str(ticket.reason) ?? '',
    anonymous: ticket.isAnonymous === true,
    priority: str(ticket.priority) ?? undefined,
    tags: Array.isArray(ticket.tags) ? (ticket.tags as string[]) : undefined,
    timestamp: Date.now(),
  });
}

/** `ticket.updated` pour un appelant qui n'a que l'identifiant : relit le ticket après l'écriture. */
export async function publishTicketUpdated(ticketId: string, actorId: string): Promise<void> {
  const ticket = await prisma.ticket.findUnique({ where: { id: ticketId } });
  if (ticket) publishTicketLifecycle('UPDATED', { ...ticket }, actorId);
}

/**
 * Cree le salon, le fil ou la conversation MP d'un ticket puis y depose le
 * message d'accueil.
 *
 * Separee de `executeTicketCreation` parce qu'elle sert aussi a la validation
 * prealable : une demande acceptee des heures plus tard n'a plus d'interaction
 * a repondre, seulement un ticket a materialiser. Elle leve donc une erreur
 * porteuse d'un message lisible au lieu de repondre elle-meme.
 *
 * Quand une limite Discord bloque la creation (salons, categorie, fils
 * actifs), le ticket part en file d'attente : le resultat porte `queued` et un
 * message qui l'explique au membre.
 */
export async function createTicketWorkspace(
  client: Client,
  params: TicketWorkspaceParams,
): Promise<TicketWorkspaceResult> {
  try {
    return await buildTicketWorkspace(client, params);
  } catch (err) {
    if (!(err instanceof TicketCapacityError)) throw err;
    if (params.queueWhenFull === false) {
      // Le mode fil enregistre la ligne avant de creer le fil : sans place,
      // elle resterait OPEN sans espace ou ecrire.
      if (err.ticketId && err.ticketId !== params.existingTicketId) {
        await prisma.ticket.delete({ where: { id: err.ticketId } }).catch(() => null);
      }
      throw err;
    }
    return queueTicketWorkspace(client, params, err);
  }
}

/**
 * Met le ticket en file d'attente. La ligne existante est reprise (mode fil,
 * demande validee, nouvelle tentative depuis la file) ; sinon une ligne neuve
 * est ouverte. Un ticket deja en file garde sa date d'entree, donc sa place.
 */
async function queueTicketWorkspace(
  client: Client,
  params: TicketWorkspaceParams,
  err: TicketCapacityError,
): Promise<TicketWorkspaceResult> {
  const { guild, user, ticketType, guildConfig, reason, description, locale } = params;
  const rowId = err.ticketId ?? params.existingTicketId ?? null;
  const existing = rowId
    ? await prisma.ticket.findUnique({ where: { id: rowId }, select: { id: true, queuedAt: true } })
    : null;

  const queueData = {
    status: 'QUEUED' as const,
    queueScope: err.scope,
    queuedAt: existing?.queuedAt ?? new Date(),
    channelId: null,
    threadId: null,
  };

  const ticketMode = ticketType.mode || guildConfig.ticketMode || 'CHANNEL';
  const ticket = existing
    ? await prisma.ticket.update({ where: { id: existing.id }, data: queueData })
    : await prisma.ticket.create({
      data: {
        guildId: guild.id,
        mode: ticketMode,
        ticketTypeId: ticketType.id || null,
        ticketTypeLabel: ticketType.label,
        staffRoleId: resolveTicketRoles(guildConfig, { ticketTypeId: ticketType.id }).staff[0] ?? null,
        categoryId: null,
        userId: user.id,
        username: user.username,
        reason,
        description,
        lockUntilClaim: ticketMode !== 'DM' && resolveLockUntilClaim(ticketType, guildConfig),
        ...queueData,
      },
    });

  const position = await prisma.ticket.count({
    where: { guildId: guild.id, status: 'QUEUED', queuedAt: { lte: queueData.queuedAt } },
  });

  // Une nouvelle tentative qui echoue encore n'est pas une nouvelle entree :
  // ni journal, ni alerte.
  if (!existing?.queuedAt) {
    logger.warn('Ticket', `Limite Discord atteinte sur ${guild.id} (${err.scope}) : ticket ${ticket.id} en file d'attente, position ${position}.`);
    if (position === 1) await alertStaffQueueStarted(client, guildConfig, err, locale).catch(() => null);
  }
  broadcastDashboardStateChange(guild.id, 'tickets_updated');

  return {
    ticketId: ticket.id,
    queued: true,
    queueScope: err.scope,
    userMessage: m.y3_ticket_queued_message({ limit: capacityLimitLabel(err.limit, locale), position }, { locale }),
  };
}

/**
 * Previent le staff qu'une file d'attente vient de se former. Une seule
 * alerte, au premier ticket : c'est au staff de liberer de la place, et un
 * message par ticket noierait le salon de logs.
 */
async function alertStaffQueueStarted(client: Client, guildConfig: GuildConfig, err: TicketCapacityError, locale: BotLocale): Promise<void> {
  const logChannelId = guildConfig.ticketLogChannelId;
  if (!logChannelId) return;
  const channel = await client.channels.fetch(logChannelId).catch(() => null);
  if (!(channel instanceof TextChannel)) return;

  await channel.send({
    embeds: [
      new EmbedBuilder()
        .setTitle(m.y3_ticket_queue_alert_title({}, { locale }))
        .setDescription(
          `${m.y3_ticket_queue_alert_desc({ limit: capacityLimitLabel(err.limit, locale) }, { locale })}\n\n` +
          (err.limit === 'ACTIVE_THREADS'
            ? m.y3_ticket_queue_alert_threads({}, { locale })
            : m.y3_ticket_queue_alert_channels({}, { locale })),
        )
        .setColor(COLORS.warning as ColorResolvable)
        .setTimestamp(),
    ],
    allowedMentions: { parse: [] },
  });
}

async function buildTicketWorkspace(
  client: Client,
  params: TicketWorkspaceParams,
): Promise<TicketWorkspaceResult> {
  const { guild, user, ticketType, guildConfig, reason, description, locale, existingTicketId } = params;
  const guildId = guild.id;

  const ticketMode = ticketType.mode || guildConfig.ticketMode || 'CHANNEL';
  const isAnonymous = ticketType.anonymous === true && ticketMode === 'DM';
  const useStaffServerRelay = ticketType.staffServerRelay === true;
  // Un ticket MP n'a pas de salon a verrouiller : le reglage ne s'y applique pas.
  const lockUntilClaim = ticketMode !== 'DM' && resolveLockUntilClaim(ticketType, guildConfig);

  /** Complete la demande deja validee, ou ouvre une ligne neuve. */
  const persistTicket = async (data: Record<string, unknown>) => {
    if (existingTicketId) {
      return prisma.ticket.update({
        where: { id: existingTicketId },
        data: { ...data, rejectionReason: null, queueScope: null },
      });
    }
    return prisma.ticket.create({ data: data as never });
  };

  const roles = resolveTicketRoles(guildConfig, { ticketTypeId: ticketType.id });
  const ticketStaffRoleId = roles.staff[0] ?? null;
  const staffMention = roleMentions(roles.ping);

  if (ticketMode === 'DM') {
    // ─── Mode DM : ticket via messages privés ───────────────────────
    let relayChannel: TextChannel | null = null;
    let staffServerGuildId: string | null = null;

    if (useStaffServerRelay) {
      const staffLink = await prisma.staffServerLink.findFirst({
        where: { mainGuildId: guildId, enabled: true },
      });
      if (staffLink) {
        staffServerGuildId = staffLink.staffGuildId;
        const staffGuild = client.guilds.cache.get(staffLink.staffGuildId);
        const logChannelId = staffLink.staffLogChannelId;
        if (logChannelId && staffGuild) {
          const ch = staffGuild.channels.cache.get(logChannelId);
          if (ch instanceof TextChannel) relayChannel = ch;
        }
        if (!relayChannel && staffGuild) {
          const fallback = staffGuild.channels.cache.find(
            (c) => c instanceof TextChannel && c.name.includes('ticket'),
          );
          if (fallback instanceof TextChannel) relayChannel = fallback;
        }
      }
    }

    if (!relayChannel) {
      const relayChannelId = guildConfig.ticketDmRelayChannelId || guildConfig.ticketLogChannelId;
      const fetched = relayChannelId ? await client.channels.fetch(relayChannelId).catch(() => null) : null;
      if (fetched instanceof TextChannel) relayChannel = fetched;
    }

    if (!relayChannel) {
      throw new Error(m.y3_ticket_no_relay_channel({}, { locale }));
    }

    const displayName = isAnonymous ? m.y3_ticket_anonymous_member({}, { locale }) : user.username;

    const ticket = await persistTicket({
      guildId,
      mode: 'DM',
      ticketTypeId: ticketType.id || null,
      ticketTypeLabel: ticketType.label,
      staffRoleId: ticketStaffRoleId,
      categoryId: null,
      userId: user.id,
      username: user.username,
      reason,
      description,
      status: 'OPEN',
      isAnonymous,
      staffServerGuildId,
    });

    const threadName = isAnonymous
      ? m.y3_ticket_anonymous_thread({ reason }, { locale }).slice(0, 100)
      : `🎫 ${user.username} - ${reason}`.slice(0, 100);

    const thread = await guardTicketCapacity(() => relayChannel.threads.create({
      name: threadName,
      autoArchiveDuration: 10080,
      reason: m.y3_ticket_dm_thread_reason({ user: displayName }, { locale })
    }), { guildId: relayChannel.guildId, ticketId: ticket.id });

    await prisma.ticket.update({ where: { id: ticket.id }, data: { threadId: thread.id } });

    const creatorLine = isAnonymous
      ? m.y3_ticket_creator_anonymous({}, { locale })
      : m.y3_ticket_creator({ id: user.id, user: user.username }, { locale });

    const welcomeColorHex = guildConfig.ticketWelcomeColor || '#5865F2';
    const color = panelColor(welcomeColorHex);

    const staffEmbed = new EmbedBuilder()
      .setTitle(m.y3_ticket_new_dm_ticket_title({ type: ticketType.label }, { locale }))
      .setDescription(`${creatorLine}\n${m.y3_ticket_dm_staff_body({ reason, description }, { locale })}`)
      .setColor(color)
      .setTimestamp()
      .setFooter({ text: `Kotbo · Ticket ID: ${ticket.id}` });

    const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
      new ButtonBuilder().setCustomId(`ticket:claim:${ticket.id}`).setLabel(m.y3_ticket_btn_claim({}, { locale })).setStyle(ButtonStyle.Primary).setEmoji('🛠️'),
      new ButtonBuilder().setCustomId(`ticket:info:${ticket.id}`).setLabel(m.y3_ticket_btn_member_info({}, { locale })).setStyle(ButtonStyle.Secondary).setEmoji('🔍'),
      new ButtonBuilder().setCustomId(`ticket:macros:${ticket.id}`).setLabel(m.y3_ticket_btn_macros({}, { locale })).setStyle(ButtonStyle.Secondary).setEmoji('⚡'),
      new ButtonBuilder().setCustomId(`ticket:close:${ticket.id}`).setLabel(m.y3_ticket_btn_close({}, { locale })).setStyle(ButtonStyle.Danger).setEmoji('🔒')
    );

    if (staffMention) await thread.send({ content: staffMention, allowedMentions: { roles: roles.ping } });
    await thread.send({ embeds: [staffEmbed], components: [row] });

    const notice = outOfHoursNotice(guildConfig, locale);
    const dmNotice = notice ? `\n\n${notice}` : '';
    const dmEmbed = new EmbedBuilder()
      .setTitle(m.y3_ticket_dm_opened_title({ guild: guild.name }, { locale }))
      .setDescription(`${m.y3_ticket_dm_opened_body({ reason, description }, { locale })}${dmNotice}`)
      .setColor(color)
      .setTimestamp()
      .setFooter({ text: `Kotbo · Ticket ID: ${ticket.id}` });

    try {
      const dmUser = await client.users.fetch(user.id);
      await dmUser.send({ embeds: [dmEmbed], allowedMentions: { parse: [] } });
    } catch {
      await thread.send({ embeds: [errorEmbed(m.y3_ticket_dm_blocked_title({}, { locale }), m.y3_ticket_dm_blocked_mode({ id: user.id }, { locale }))], allowedMentions: { parse: [] } });
    }

    await logTicketEvent(client, guildConfig, 'OPENED', ticket, user);
    handOverToRust(guildId, ticket, true);
    publishTicketCreated(ticket, null);
    await autoAssign(client, ticket);

    return {
      ticketId: ticket.id,
      userMessage: m.y3_ticket_created_dm({}, { locale }),
    };

  } else if (ticketMode === 'THREAD') {
    // ─── Mode Thread : ticket dans un fil de discussion ─────────────
    const parentChannelId = guildConfig.ticketChannelId || guildConfig.ticketLogChannelId;
    const parentChannel = parentChannelId ? await client.channels.fetch(parentChannelId).catch(() => null) : null;

    if (!parentChannel || !(parentChannel instanceof TextChannel)) {
      throw new Error(m.y3_ticket_no_thread_channel({}, { locale }));
    }

    const ticket = await persistTicket({
      guildId,
      mode: 'THREAD',
      ticketTypeId: ticketType.id,
      ticketTypeLabel: ticketType.label,
      staffRoleId: ticketStaffRoleId,
      categoryId: null,
      userId: user.id,
      username: user.username,
      reason,
      description,
      status: 'OPEN',
      lockUntilClaim,
    });

    const thread = await guardTicketCapacity(() => parentChannel.threads.create({
      name: `🎫 ${user.username} - ${reason}`.slice(0, 100),
      autoArchiveDuration: 10080,
      type: ChannelType.PrivateThread,
      reason: m.y3_ticket_thread_reason({ user: user.username }, { locale })
    }), { guildId: parentChannel.guildId, ticketId: ticket.id });

    await thread.members.add(user.id).catch(() => null);

    await prisma.ticket.update({ where: { id: ticket.id }, data: { threadId: thread.id, channelId: thread.id } });

    const welcomeContainer = buildTicketWelcomeContainer(
      guildConfig,
      ticketType,
      ticket,
      user,
      staffMention,
      reason,
      description,
      locale
    );

    const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
      new ButtonBuilder().setCustomId(`ticket:claim:${ticket.id}`).setLabel(m.y3_ticket_btn_claim({}, { locale })).setStyle(ButtonStyle.Primary).setEmoji('🛠️'),
      new ButtonBuilder().setCustomId(`ticket:info:${ticket.id}`).setLabel(m.y3_ticket_btn_member_info({}, { locale })).setStyle(ButtonStyle.Secondary).setEmoji('🔍'),
      new ButtonBuilder().setCustomId(`ticket:macros:${ticket.id}`).setLabel(m.y3_ticket_btn_macros({}, { locale })).setStyle(ButtonStyle.Secondary).setEmoji('⚡'),
      new ButtonBuilder().setCustomId(`ticket:close:${ticket.id}`).setLabel(m.y3_ticket_btn_close({}, { locale })).setStyle(ButtonStyle.Danger).setEmoji('🔒')
    );

    await thread.send({
      components: [welcomeContainer, row],
      flags: MessageFlags.IsComponentsV2,
      allowedMentions: { users: [user.id], roles: roles.ping },
    });

    // Le verrou vient apres l'accueil : un fil verrouille n'accepte plus que
    // les messages des moderateurs.
    if (lockUntilClaim) {
      await thread.send({ embeds: [buildTicketLockNoticeEmbed(staffMention, locale)], allowedMentions: { parse: [] } }).catch(() => null);
      await thread.setLocked(true, m.y3_ticket_lock_wait_reason({}, { locale })).catch(() => null);
    }

    // Macros a envoi automatique : posees apres l'accueil, avant le verrou
    // d'attente, pour que le membre les lise meme si le salon se ferme ensuite.
    await sendAutoMacros({ channel: thread, guildId, guildName: guild.name, ticket }).catch(() => null);

    await logTicketEvent(client, guildConfig, 'OPENED', ticket, user);
    handOverToRust(guildId, ticket, !lockUntilClaim);
    publishTicketCreated(ticket, thread.id);
    await autoAssign(client, ticket);

    return {
      ticketId: ticket.id,
      userMessage: lockUntilClaim
        ? m.y3_ticket_created_locked({ channel: `<#${thread.id}>` }, { locale })
        : m.y3_ticket_created({ channel: `<#${thread.id}>` }, { locale }),
    };

  } else {
    // ─── Mode CHANNEL (défaut) : créer un salon texte ───────────────

    // Tickets internes : le salon est créé sur le serveur staff lié (si configuré)
    let targetGuild = guild;
    let onStaffServer = false;
    let staffLinkForTicket: { staffGuildId: string; simpleStaffRoleId: string | null } | null = null;

    if (ticketType.staffServerChannel) {
      const staffLink = await prisma.staffServerLink.findFirst({
        where: { mainGuildId: guildId, enabled: true },
        select: { staffGuildId: true, simpleStaffRoleId: true },
      });
      const staffGuild = staffLink ? client.guilds.cache.get(staffLink.staffGuildId) : null;
      if (staffGuild) {
        targetGuild = staffGuild;
        onStaffServer = true;
        staffLinkForTicket = staffLink;
      } else {
        logger.warn('Ticket', `Ticket interne demandé mais serveur staff introuvable pour ${guildId} - repli sur le serveur principal.`);
      }
    }

    const ticketCategoryId = onStaffServer
      ? (ticketType.staffServerCategoryId || null)
      : (ticketType.categoryId || guildConfig.ticketCategoryId || null);
    const ticketCategory = ticketCategoryId
      ? targetGuild.channels.cache.get(ticketCategoryId)
      : null;

    const cleanedUsername = user.username.replace(/[^a-zA-Z0-9]/g, '').toLowerCase() || 'membre';
    const channelName = `ticket-${cleanedUsername}`;

    // Verrouille, le salon reste visible pour l'auteur comme pour le staff :
    // seule l'ecriture est refusee, et il faut la refuser explicitement car
    // `SendMessages` non precise s'herite de la categorie.
    const participantOverwrite = (id: string) => ({
      id,
      allow: [
        PermissionFlagsBits.ViewChannel,
        PermissionFlagsBits.ReadMessageHistory,
        PermissionFlagsBits.EmbedLinks,
        PermissionFlagsBits.AttachFiles,
        ...(lockUntilClaim ? [] : [PermissionFlagsBits.SendMessages]),
      ],
      ...(lockUntilClaim ? { deny: [PermissionFlagsBits.SendMessages] } : {}),
    });

    const permissionOverwrites: OverwriteResolvable[] = [
      {
        id: targetGuild.roles.everyone.id,
        deny: [PermissionFlagsBits.ViewChannel]
      },
      participantOverwrite(user.id),
    ];

    // Sur le serveur staff, les rôles du serveur principal n'existent pas : n'ajouter un
    // overwrite de rôle que s'il existe réellement sur la guilde cible.
    const onTarget = (roleId: string) => targetGuild.roles.cache.has(roleId);
    const fallbackRoleId = onStaffServer && !roles.staff.some(onTarget) ? staffLinkForTicket?.simpleStaffRoleId ?? null : null;
    const staffRoleForOverwrite = roles.staff.find(onTarget) ?? (fallbackRoleId && onTarget(fallbackRoleId) ? fallbackRoleId : null);
    const accessRoleIds = ticketAccessRoleIds(guildConfig, { ticketTypeId: ticketType.id, staffRoleId: staffRoleForOverwrite }).filter(onTarget);
    permissionOverwrites.push(...accessRoleIds.map(participantOverwrite));
    const pingHere = roles.ping.filter(onTarget);
    if (pingHere.length === 0 && staffRoleForOverwrite) pingHere.push(staffRoleForOverwrite);
    const channelMention = roleMentions(pingHere);

    const parentId = ticketCategory && ticketCategory.type === ChannelType.GuildCategory ? ticketCategory.id : undefined;
    const ticketChannel = await guardTicketCapacity(() => targetGuild.channels.create({
      name: channelName,
      type: ChannelType.GuildText,
      parent: parentId,
      topic: m.y3_ticket_channel_topic({ user: user.username, reason }, { locale }),
      permissionOverwrites
    }), { guildId: targetGuild.id, categoryId: parentId ?? null, ticketId: existingTicketId ?? null });

    const ticket = await persistTicket({
      guildId,
      channelId: ticketChannel.id,
      mode: 'CHANNEL',
      ticketTypeId: ticketType.id,
      ticketTypeLabel: ticketType.label,
      staffRoleId: staffRoleForOverwrite,
      categoryId: ticketCategoryId,
      userId: user.id,
      username: user.username,
      reason,
      description,
      status: 'OPEN',
      staffServerGuildId: onStaffServer ? targetGuild.id : null,
      lockUntilClaim,
    });

    const welcomeContainer = buildTicketWelcomeContainer(
      guildConfig,
      ticketType,
      ticket,
      user,
      channelMention,
      reason,
      description,
      locale
    );

    const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
      new ButtonBuilder().setCustomId(`ticket:claim:${ticket.id}`).setLabel(m.y3_ticket_btn_claim({}, { locale })).setStyle(ButtonStyle.Primary).setEmoji('🛠️'),
      new ButtonBuilder().setCustomId(`ticket:info:${ticket.id}`).setLabel(m.y3_ticket_btn_member_info({}, { locale })).setStyle(ButtonStyle.Secondary).setEmoji('🔍'),
      new ButtonBuilder().setCustomId(`ticket:macros:${ticket.id}`).setLabel(m.y3_ticket_btn_macros({}, { locale })).setStyle(ButtonStyle.Secondary).setEmoji('⚡'),
      new ButtonBuilder().setCustomId(`ticket:close:${ticket.id}`).setLabel(m.y3_ticket_btn_close({}, { locale })).setStyle(ButtonStyle.Danger).setEmoji('🔒')
    );

    await ticketChannel.send({
      components: [welcomeContainer, row],
      flags: MessageFlags.IsComponentsV2,
      allowedMentions: { users: [user.id], roles: pingHere },
    });

    if (lockUntilClaim) {
      await ticketChannel.send({ embeds: [buildTicketLockNoticeEmbed(channelMention, locale)], allowedMentions: { parse: [] } }).catch(() => null);
    }

    await sendAutoMacros({ channel: ticketChannel, guildId, guildName: targetGuild.name, ticket }).catch(() => null);

    await logTicketEvent(client, guildConfig, 'OPENED', ticket, user);
    handOverToRust(guildId, ticket, !lockUntilClaim);
    publishTicketCreated(ticket, onStaffServer ? null : ticketChannel.id);
    await autoAssign(client, ticket);

    // <#id> ne résout pas entre serveurs : URL complète quand le ticket vit sur le serveur staff
    const channelRef = onStaffServer
      ? `https://discord.com/channels/${targetGuild.id}/${ticketChannel.id}`
      : `<#${ticketChannel.id}>`;

    return {
      ticketId: ticket.id,
      userMessage: lockUntilClaim
        ? m.y3_ticket_created_locked({ channel: channelRef }, { locale })
        : m.y3_ticket_created_success({ channel: channelRef }, { locale }),
    };
  }
}

const ticketLockNoticeTitle = (locale: BotLocale): string => m.y3_ticket_lock_notice_title({}, { locale });

/**
 * Annonce la prise en charge d'un ticket. Si l'encart « Ticket verrouillé »
 * est encore dans le salon, il est remplacé par l'annonce plutôt que laissé
 * au-dessus d'elle : il n'a plus rien de vrai une fois le ticket pris en
 * charge, et deux encarts à la suite se contredisaient.
 */
export async function announceTicketClaim(
  channel: TextChannel | ThreadChannel,
  embed: EmbedBuilder,
  options: { content?: string; mentionUserIds?: string[] } = {},
): Promise<void> {
  const allowedMentions = { users: options.mentionUserIds ?? [] };
  const recent = await channel.messages.fetch({ limit: 50 }).catch(() => null);
  const notice = recent?.find((message) =>
    message.author.id === channel.client.user?.id && (['fr', 'en'] as const).some((locale) => message.embeds[0]?.title === ticketLockNoticeTitle(locale)));
  if (notice) {
    const edited = await notice.edit({ embeds: [embed], allowedMentions }).then(() => true).catch(() => false);
    // Le contenu d'un message modifié ne notifie personne : la mention part
    // dans un message à part, sans second encart.
    if (edited) {
      if (options.content) await channel.send({ content: options.content, allowedMentions }).catch(() => null);
      return;
    }
  }
  await channel.send({ ...(options.content ? { content: options.content } : {}), embeds: [embed], allowedMentions }).catch(() => null);
}

/** Encart depose dans un ticket verrouille pour expliquer l'absence d'ecriture. */
function buildTicketLockNoticeEmbed(staffMention: string | null, locale: BotLocale): EmbedBuilder {
  return new EmbedBuilder()
    .setTitle(ticketLockNoticeTitle(locale))
    .setDescription(m.y3_ticket_lock_notice_desc({ staff: staffMention ? ` (${staffMention})` : '' }, { locale }))
    .setColor(COLORS.warning as ColorResolvable)
    .setTimestamp();
}

/**
 * Enregistre une demande de ticket en attente et depose sa carte de validation
 * dans le salon prevu. Aucun salon de ticket n'est cree a ce stade.
 */
export async function createPendingTicketRequest(
  client: Client,
  params: Omit<TicketWorkspaceParams, 'existingTicketId'>,
): Promise<TicketWorkspaceResult> {
  const { guild, user, ticketType, guildConfig, reason, description, locale } = params;
  const approvalsRequired = normalizeApprovalsRequired(guildConfig.ticketApprovalsRequired);

  const reviewChannelId = guildConfig.ticketApprovalChannelId || guildConfig.ticketLogChannelId;
  const reviewChannel = reviewChannelId
    ? await client.channels.fetch(reviewChannelId).catch(() => null)
    : null;

  if (!reviewChannel || !(reviewChannel instanceof TextChannel)) {
    throw new Error(m.y3_ticket_no_review_channel({}, { locale }));
  }

  const ticketMode = ticketType.mode || guildConfig.ticketMode || 'CHANNEL';
  const roles = resolveTicketRoles(guildConfig, { ticketTypeId: ticketType.id });
  const ticketStaffRoleId = roles.staff[0] ?? null;

  const ticket = await prisma.ticket.create({
    data: {
      guildId: guild.id,
      mode: ticketMode,
      ticketTypeId: ticketType.id,
      ticketTypeLabel: ticketType.label,
      staffRoleId: ticketStaffRoleId,
      categoryId: null,
      userId: user.id,
      username: user.username,
      reason,
      description,
      status: 'PENDING',
      lockUntilClaim: ticketMode !== 'DM' && resolveLockUntilClaim(ticketType, guildConfig),
      reviewChannelId: reviewChannel.id,
    },
  });

  const message = await reviewChannel.send({
    content: roleMentions(roles.ping) ?? undefined,
    embeds: [buildTicketReviewEmbed(ticket, locale, { by: [], required: approvalsRequired })],
    components: [
      new ActionRowBuilder<ButtonBuilder>().addComponents(
        new ButtonBuilder().setCustomId(`ticket:approve:${ticket.id}`).setLabel(m.y3_ticket_btn_approve({}, { locale })).setStyle(ButtonStyle.Success).setEmoji('✅'),
        new ButtonBuilder().setCustomId(`ticket:reject:${ticket.id}`).setLabel(m.y3_ticket_btn_reject({}, { locale })).setStyle(ButtonStyle.Danger).setEmoji('⛔'),
        new ButtonBuilder().setCustomId(`ticket:info:${ticket.id}`).setLabel(m.y3_ticket_btn_member_info({}, { locale })).setStyle(ButtonStyle.Secondary).setEmoji('🔍'),
      new ButtonBuilder().setCustomId(`ticket:macros:${ticket.id}`).setLabel(m.y3_ticket_btn_macros({}, { locale })).setStyle(ButtonStyle.Secondary).setEmoji('⚡'),
      ),
    ],
    allowedMentions: { roles: roles.ping },
  });

  await prisma.ticket.update({ where: { id: ticket.id }, data: { reviewMessageId: message.id } });

  return {
    ticketId: ticket.id,
    userMessage: m.y3_ticket_request_sent({}, { locale }),
  };
}

/** Carte de decision affichee au staff pour une demande en attente. */
function buildTicketReviewEmbed(ticket: {
  id: string;
  userId: string;
  username: string;
  reason: string;
  description: string;
  ticketTypeLabel: string | null;
}, locale: BotLocale, approvals?: { by: string[]; required: number }): EmbedBuilder {
  const embed = new EmbedBuilder()
    .setTitle(m.y3_ticket_card_pending_title({}, { locale }))
    .setDescription(m.y3_ticket_card_pending_desc({ id: ticket.userId, user: ticket.username }, { locale }))
    .setColor(COLORS.warning as ColorResolvable)
    .addFields([
      { name: m.y3_ticket_f_type({}, { locale }), value: ticket.ticketTypeLabel || m.y3_ticket_standard_ticket({}, { locale }), inline: true },
      { name: m.y3_ticket_f_reason({}, { locale }), value: ticket.reason.slice(0, 1024) || '-', inline: true },
      { name: m.y3_ticket_f_description({}, { locale }), value: ticket.description.slice(0, 1024) || '-' },
    ])
    .setTimestamp()
    .setFooter({ text: `Kotbo · Ticket ID: ${ticket.id}` });
  // Une seule validation exigée : la carte reste celle d'avant.
  if (approvals && approvals.required > 1) {
    embed.addFields([{ name: m.tka_review_progress_title({ count: approvals.by.length, required: approvals.required }), value: approvals.by.map((id) => `<@${id}>`).join(', ') || '-' }]);
  }
  return embed;
}

/**
 * Logs ticket events in the designated logs channel.
 */
export async function logTicketEvent(
  client: Client,
  guildConfig: Record<string, unknown>,
  action: 'OPENED' | 'CLAIMED' | 'CLOSED' | 'REOPENED' | 'DELETED' | 'RENAMED'
    | 'ARCHIVED' | 'UNARCHIVED' | 'LOCKED' | 'UNLOCKED' | 'TRANSFERRED',
  ticket: Record<string, unknown>,
  executor: { id: string; username?: string; tag?: string },
  transcriptLink?: string,
  /**
   * Heure reelle des faits, quand l'appelant la connait.
   *
   * Sans elle, l'embed est horodate au moment de l'ENVOI. Trois chemins
   * appellent `channel.setName()` — plafonne par Discord a deux renommages par
   * tranche de dix minutes et par salon — juste avant de journaliser, et
   * `@discordjs/rest` ne rejette pas sur un 429 : il attend la fin de la
   * fenetre. Le log part alors plusieurs minutes apres les faits, en pretendant
   * les dater.
   */
  eventAt?: Date,
): Promise<void> {
  if (ticket?.guildId && typeof ticket.guildId === 'string') {
    broadcastDashboardStateChange(ticket.guildId, 'tickets_updated');
    publishTicketLifecycle(action, ticket, executor.id);
  }

  const logChannelId = typeof guildConfig.ticketLogChannelId === 'string' ? guildConfig.ticketLogChannelId : null;
  if (!logChannelId) return;

  // Ce point couvre les dix actions de cycle de vie d'un ticket : une lecture
  // de cache manquee y faisait disparaitre le log de TOUT le module.
  // Resolu par le serveur du ticket et non par le client : l'identifiant vient
  // du dashboard sans controle d'appartenance, et `client.channels.fetch`
  // accepterait le salon d'un autre serveur ou le bot peut ecrire.
  const source = typeof ticket.guildId === 'string' ? client.guilds.cache.get(ticket.guildId) : client;
  if (!source) return;
  const logChannel = await resolveLogChannel(source, logChannelId, 'Ticket');
  if (!logChannel) return;

  const locale: BotLocale = typeof ticket.guildId === 'string' ? await ticketLocale(client, ticket.guildId) : 'fr';
  const embed = new EmbedBuilder()
    .setTimestamp(eventAt ?? undefined)
    .setFooter({ text: `Kotbo · Ticket ID: ${ticket.id}` });

  switch (action) {
    case 'OPENED':
      embed
        .setTitle(m.y3_ticket_log_opened_title({}, { locale }))
        .setDescription(m.y3_ticket_log_opened_desc({ channelId: String(ticket.channelId) }, { locale }))
        .setColor(COLORS.success as ColorResolvable)
        .addFields([
          { name: m.y3_ticket_f_type({}, { locale }), value: String(ticket.ticketTypeLabel ?? ticket.ticketTypeId ?? m.y3_ticket_standard_ticket({}, { locale })), inline: true },
          { name: m.y3_ticket_f_creator({}, { locale }), value: `<@${ticket.userId}> (${ticket.username})`, inline: true },
          { name: m.y3_ticket_f_reason({}, { locale }), value: String(ticket.reason ?? '-'), inline: true },
          { name: m.y3_ticket_f_description({}, { locale }), value: String(ticket.description ?? '-') }
        ]);
      break;

    case 'CLAIMED':
      embed
        .setTitle(m.y3_ticket_log_claimed_title({}, { locale }))
        .setDescription(m.y3_ticket_log_claimed_desc({ channelId: String(ticket.channelId), id: executor.id }, { locale }))
        .setColor(COLORS.warning as ColorResolvable)
        .addFields([
          { name: m.y3_ticket_f_creator({}, { locale }), value: `<@${ticket.userId}>`, inline: true },
          { name: m.y3_ticket_f_staff({}, { locale }), value: `<@${executor.id}>`, inline: true }
        ]);
      break;

    case 'CLOSED':
      embed
        .setTitle(m.y3_ticket_log_closed_title({}, { locale }))
        .setDescription(m.y3_ticket_log_closed_desc({ channelId: String(ticket.channelId), id: executor.id }, { locale }))
        .setColor(COLORS.danger as ColorResolvable)
        .addFields([
          { name: m.y3_ticket_f_creator({}, { locale }), value: `<@${ticket.userId}>`, inline: true },
          { name: m.y3_ticket_f_closed_by({}, { locale }), value: `<@${executor.id}>`, inline: true }
        ]);
      break;

    case 'REOPENED':
      embed
        .setTitle(m.y3_ticket_log_reopened_title({}, { locale }))
        .setDescription(m.y3_ticket_log_reopened_desc({ channelId: String(ticket.channelId), id: executor.id }, { locale }))
        .setColor(COLORS.primary as ColorResolvable)
        .addFields([
          { name: m.y3_ticket_f_creator({}, { locale }), value: `<@${ticket.userId}>`, inline: true },
          { name: m.y3_ticket_f_reopened_by({}, { locale }), value: `<@${executor.id}>`, inline: true }
        ]);
      break;

    case 'DELETED':
      embed
        .setTitle(m.y3_ticket_log_deleted_title({}, { locale }))
        .setDescription(m.y3_ticket_log_deleted_desc({ user: String(ticket.username), id: executor.id }, { locale }))
        .setColor(0x000000)
        .addFields([
          { name: m.y3_ticket_f_creator({}, { locale }), value: `<@${ticket.userId}>`, inline: true },
          { name: m.y3_ticket_f_deleted_by({}, { locale }), value: `<@${executor.id}>`, inline: true }
        ]);

      if (transcriptLink) {
        embed.addFields([{ name: m.y3_ticket_f_public_transcript({}, { locale }), value: m.y3_ticket_view_transcript_link({ url: transcriptLink }, { locale }) }]);
      }
      break;

    case 'ARCHIVED':
      embed
        .setTitle(m.y3_ticket_log_archived_title({}, { locale }))
        .setDescription(m.y3_ticket_log_archived_desc({ user: String(ticket.username), id: executor.id }, { locale }))
        .setColor(COLORS.warning as ColorResolvable)
        .addFields([
          { name: m.y3_ticket_f_creator({}, { locale }), value: `<@${ticket.userId}>`, inline: true },
          { name: m.y3_ticket_f_archived_by({}, { locale }), value: `<@${executor.id}>`, inline: true },
        ]);
      if (transcriptLink) {
        embed.addFields([{ name: m.y3_ticket_transcript({}, { locale }), value: m.y3_ticket_view_transcript_link({ url: transcriptLink }, { locale }) }]);
      }
      break;

    case 'UNARCHIVED':
      embed
        .setTitle(m.y3_ticket_log_unarchived_title({}, { locale }))
        .setDescription(m.y3_ticket_log_unarchived_desc({ user: String(ticket.username), id: executor.id }, { locale }))
        .setColor(COLORS.primary as ColorResolvable)
        .addFields([
          { name: m.y3_ticket_f_creator({}, { locale }), value: `<@${ticket.userId}>`, inline: true },
          { name: m.y3_ticket_f_unarchived_by({}, { locale }), value: `<@${executor.id}>`, inline: true },
        ]);
      break;

    case 'LOCKED':
      embed
        .setTitle(m.y3_ticket_log_locked_title({}, { locale }))
        .setDescription(m.y3_ticket_log_locked_desc({ user: String(ticket.username), id: executor.id }, { locale }))
        .setColor(COLORS.warning as ColorResolvable)
        .addFields([
          { name: m.y3_ticket_f_creator({}, { locale }), value: `<@${ticket.userId}>`, inline: true },
          { name: m.y3_ticket_f_locked_by({}, { locale }), value: `<@${executor.id}>`, inline: true },
          { name: m.y3_ticket_f_expiry({}, { locale }), value: transcriptLink || m.y3_ticket_no_expiry({}, { locale }), inline: true },
        ]);
      break;

    case 'UNLOCKED':
      embed
        .setTitle(m.y3_ticket_log_unlocked_title({}, { locale }))
        .setDescription(m.y3_ticket_log_unlocked_desc({ user: String(ticket.username), id: executor.id }, { locale }))
        .setColor(COLORS.primary as ColorResolvable)
        .addFields([
          { name: m.y3_ticket_f_creator({}, { locale }), value: `<@${ticket.userId}>`, inline: true },
          { name: m.y3_ticket_f_unlocked_by({}, { locale }), value: `<@${executor.id}>`, inline: true },
        ]);
      break;

    case 'TRANSFERRED': {
      const locale = await resolveGuildLocale(String(ticket.guildId), 'preferredLocale' in source ? source.preferredLocale : null);
      embed
        .setTitle(m.tkx_log_title({}, { locale }))
        .setDescription(m.tkx_log_desc({ channel: `<#${ticket.channelId}>`, actor: `<@${executor.id}>` }, { locale }))
        .setColor(COLORS.primary as ColorResolvable)
        .addFields([
          { name: m.tkx_log_field_creator({}, { locale }), value: `<@${ticket.userId}>`, inline: true },
          { name: m.tkx_log_field_transfer({}, { locale }), value: transcriptLink || '-', inline: true },
        ]);
      break;
    }

    case 'RENAMED':
      embed
        .setTitle(m.y3_ticket_log_renamed_title({}, { locale }))
        .setDescription(m.y3_ticket_log_renamed_desc({ channelId: String(ticket.channelId), name: transcriptLink || m.y3_ticket_unknown({}, { locale }), id: executor.id }, { locale }))
        .setColor(COLORS.primary as ColorResolvable)
        .addFields([
          { name: m.y3_ticket_f_creator({}, { locale }), value: `<@${ticket.userId}>`, inline: true },
          { name: m.y3_ticket_f_renamed_by({}, { locale }), value: `<@${executor.id}>`, inline: true }
        ]);
      break;
  }

  try {
    await logChannel.send({ embeds: [embed], allowedMentions: { parse: [] } });
  } catch (err) {
    logger.error('Ticket', 'Error sending to ticket log channel:', err);
  }
}

/**
 * Finds the initial welcome message of a ticket.
 */
export async function findTicketWelcomeMessage(
  channel: TextChannel | ThreadChannel,
  ticketId: string
): Promise<Message | null> {
  try {
    const messages = await channel.messages.fetch({ limit: 100 }).catch(() => null);
    if (!messages) return null;
    const marker = `Ticket ID: ${ticketId}`;

    return messages.find(msg => {
      if (!msg.author.bot) return false;

      for (const component of msg.components as unknown[]) {
        const c = component as { type: ComponentType; content?: string; components?: { type: ComponentType; content?: string }[] };
        if (c.type === ComponentType.TextDisplay && c.content?.includes(marker)) return true;
        if (c.type === ComponentType.Container && c.components) {
          for (const nested of c.components) {
            if (nested.type === ComponentType.TextDisplay && nested.content?.includes(marker)) return true;
          }
        }
      }
      return false;
    }) || null;
  } catch (err) {
    logger.error('Ticket', `Error finding welcome message for ticket ${ticketId}:`, err);
    return null;
  }
}

/**
 * Boutons proposés au staff sur un ticket clos. Recalculés à chaque changement
 * d'état plutôt que figés : le verrou et l'archivage se reflètent dans les
 * libellés, sinon un staff clique « Supprimer » sur un ticket protégé pour se
 * voir refuser sans avoir été prévenu.
 */
export function buildClosedTicketButtons(ticket: Ticket, locale: BotLocale = 'fr'): ButtonBuilder[] {
  const lock = resolveDeletionLock(ticket);
  const buttons: ButtonBuilder[] = [
    new ButtonBuilder().setCustomId(`ticket:reopen:${ticket.id}`).setLabel(m.y3_ticket_btn_reopen({}, { locale })).setStyle(ButtonStyle.Success).setEmoji('🔓'),
  ];

  buttons.push(ticket.status === 'ARCHIVED'
    ? new ButtonBuilder().setCustomId(`ticket:unarchive:${ticket.id}`).setLabel(m.y3_ticket_btn_unarchive({}, { locale })).setStyle(ButtonStyle.Primary).setEmoji('📤')
    : new ButtonBuilder().setCustomId(`ticket:archive:${ticket.id}`).setLabel(m.y3_ticket_btn_archive({}, { locale })).setStyle(ButtonStyle.Secondary).setEmoji('📦'));

  buttons.push(
    lock.locked
      ? new ButtonBuilder().setCustomId(`ticket:unlock:${ticket.id}`).setLabel(m.y3_ticket_btn_unlock({}, { locale })).setStyle(ButtonStyle.Secondary).setEmoji('🔓')
      : new ButtonBuilder().setCustomId(`ticket:lock:${ticket.id}`).setLabel(m.y3_ticket_btn_lock({}, { locale })).setStyle(ButtonStyle.Secondary).setEmoji('🔐'),
    // Le bouton reste visible mais inerte sous verrou : le masquer laisserait
    // croire que la suppression n'existe pas sur ce ticket.
    new ButtonBuilder().setCustomId(`ticket:delete:${ticket.id}`).setLabel(m.y3_ticket_btn_delete({}, { locale })).setStyle(ButtonStyle.Danger).setEmoji('🗑️').setDisabled(lock.locked),
  );

  return buttons;
}

export async function closeTicket(
  client: Client,
  ticketId: string,
  closedByUserId: string,
  closedByUsername: string
): Promise<Ticket | null> {
  const ticket = await prisma.ticket.findUnique({
    where: { id: ticketId }
  });
  if (!ticket || ticket.status === 'CLOSED') return ticket || null;

  const guildConfig = await prisma.guild.findUnique({
    where: { id: ticket.guildId }
  });
  if (!guildConfig) return null;
  const locale = await ticketLocale(client, ticket.guildId);

  // Conditionnelle : deux clics sur « Fermer » passent tous deux la lecture
  // ci-dessus, et chacun publierait `ticket:closed`.
  const { count } = await prisma.ticket.updateMany({
    where: { id: ticketId, status: { not: 'CLOSED' } },
    data: {
      status: 'CLOSED',
      closedById: closedByUserId,
      closedByName: closedByUsername,
      closedAt: new Date(),
      ...RESET_AUTOMATIONS,
    }
  });
  const updatedTicket = await prisma.ticket.findUnique({ where: { id: ticketId } });
  if (count === 0 || !updatedTicket) return updatedTicket;

  const channelId = ticket.channelId || ticket.threadId;
  if (channelId) {
    const channel = client.channels.cache.get(channelId) || await client.channels.fetch(channelId).catch(() => null);
    if (channel && (channel instanceof TextChannel || channel.isThread())) {
      const ticketChannel = channel as TextChannel;
      // En arriere-plan : le plafond de renommage Discord peut faire attendre des
      // minutes, et une fermeture tardive ecraserait l'embed d'une reouverture.
      void renameChannelToClosed(client, ticketChannel.id).catch(() => null);

      // Retirer les permissions d'écriture et lecture de l'opener
      try {
        if (ticketChannel.permissionOverwrites && typeof ticketChannel.permissionOverwrites.edit === 'function') {
          await ticketChannel.permissionOverwrites.edit(ticket.userId, {
            ViewChannel: false,
            SendMessages: false
          });
        }
      } catch (err) {
        logger.error('Ticket', 'Error removing opener permissions from closed channel:', err);
      }

      // Mettre à jour le container V2 du message de bienvenue s'il existe
      try {
        const welcomeMessage = await findTicketWelcomeMessage(ticketChannel, ticketId);
        if (welcomeMessage) {
          const bodyText = m.y3_ticket_body_closed({ id: closedByUserId, author: ticket.userId, reason: ticket.reason, description: ticket.description }, { locale });
          const updatedContainer = buildTicketStatusContainer(ticket, bodyText, COLORS_RAW.danger, locale);

          // Disable all button components carried over from the original message
          const disabledRows = welcomeMessage.components
            .filter((component) => component.type === ComponentType.ActionRow)
            .map((actionRow) => {
              const newRow = new ActionRowBuilder<ButtonBuilder>();
              for (const comp of actionRow.components) {
                if (comp.type === ComponentType.Button) {
                  newRow.addComponents(ButtonBuilder.from(comp).setDisabled(true));
                }
              }
              return newRow;
            })
            .filter((row: ActionRowBuilder<ButtonBuilder>) => row.components.length > 0);

          await welcomeMessage.edit({
            components: [updatedContainer, ...disabledRows],
            flags: MessageFlags.IsComponentsV2,
            allowedMentions: { users: [...new Set([closedByUserId, ticket.userId])] },
          }).catch(() => null);
        }
      } catch (err) {
        logger.error('Ticket', 'Error updating welcome message container on close:', err);
      }

      const closeEmbed = new EmbedBuilder()
        .setTitle(m.y3_ticket_log_closed_title({}, { locale }))
        .setDescription(m.y3_ticket_close_embed_desc({ id: closedByUserId }, { locale }))
        .setColor(COLORS.danger as ColorResolvable)
        .setTimestamp();

      const row = new ActionRowBuilder<ButtonBuilder>().addComponents(...buildClosedTicketButtons(updatedTicket, locale));

      await ticketChannel.send({ embeds: [closeEmbed], components: [row], allowedMentions: { users: [closedByUserId] } }).catch(() => null);
    }
  }

  // Logger
  // `closedAt` a ete pose en base avant le renommage plafonne : c'est l'heure
  // des faits, pas celle ou le log finit par partir.
  await logTicketEvent(
    client,
    guildConfig,
    'CLOSED',
    updatedTicket,
    { id: closedByUserId, username: closedByUsername },
    undefined,
    updatedTicket.closedAt ?? undefined,
  );

  kotboEventBus.publish('ticket:closed', {
    guildId: updatedTicket.guildId,
    ticketId: updatedTicket.id,
    userId: updatedTicket.userId,
    userTag: updatedTicket.username,
    closedById: closedByUserId,
    claimedById: updatedTicket.claimedById,
    channelId: ticketGuildChannelId(updatedTicket),
    ticketTypeId: updatedTicket.ticketTypeId,
    ticketTypeLabel: updatedTicket.ticketTypeLabel,
    subject: updatedTicket.reason,
    openedAt: updatedTicket.createdAt.getTime(),
    anonymous: updatedTicket.isAnonymous,
    timestamp: Date.now(),
  });

  // Satisfaction survey
  try {
    const { sendSatisfactionSurvey } = await import('./ticketSatisfactionService.js');
    await sendSatisfactionSurvey(client, ticket.guildId, ticketId, ticket.userId, ticket.claimedById ?? undefined);
  } catch (err) {
    logger.error('Ticket', 'Erreur envoi sondage satisfaction:', err);
  }

  return updatedTicket;
}

export async function renameChannelToClosed(client: Client, channelId: string): Promise<void> {
  const channel = await client.channels.fetch(channelId).catch(() => null);
  if (channel && channel instanceof TextChannel) {
    const currentName = channel.name;
    const locale = await ticketLocale(client, channel.guildId);
    const prefix = m.y3_ticket_closed_prefix({}, { locale });
    const newName = currentName.startsWith('ticket-') ? currentName.replace(/^ticket-/, `${prefix}-`) : `${prefix}-${currentName}`;
    if (newName !== currentName) {
      await channel.setName(newName, m.y3_ticket_closed_reason({}, { locale })).catch((err) => 
        logger.error('Ticket', `Error renaming channel ${channelId} to closed:`, err)
      );
    }
  }
}

export async function renameChannelToOpen(client: Client, channelId: string): Promise<void> {
  const channel = await client.channels.fetch(channelId).catch(() => null);
  if (channel && channel instanceof TextChannel) {
    const currentName = channel.name;
    const newName = /^(fermé|fermer|closed)-/.test(currentName) ? currentName.replace(/^(fermé|fermer|closed)-/, 'ticket-') : `ticket-${currentName}`;
    if (newName !== currentName) {
      await channel.setName(newName, m.y3_ticket_reopened_title({}, { locale: await ticketLocale(client, channel.guildId) })).catch((err) => 
        logger.error('Ticket', `Error renaming channel ${channelId} to open:`, err)
      );
    }
  }
}
