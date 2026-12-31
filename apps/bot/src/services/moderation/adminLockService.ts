import type { Prisma } from '@prisma/client';
// ============================================================================
// ADMIN PERMISSION LOCK
// Empêche l'octroi non autorisé de la permission ADMINISTRATOR (défense contre
// un compte staff/admin compromis). Deux voies :
//  - bot-mediated (slash commands, MCP, dashboard) : bloquée avant application,
//    remplacée par une demande d'approbation (owner + rôles "sécurité").
//  - native Discord (hors bot) : impossible à bloquer a priori, détectée via
//    l'audit log puis annulée automatiquement (auto-revert).
// Sous-fonctionnalité additionnelle : suspension automatique des rôles admin
// d'un exécutant en cas de rafale d'actions destructrices (signe de raid).
// ============================================================================

import {
  type GuildMember,
  ActionRowBuilder,
  ButtonBuilder,
  ButtonStyle,
  EmbedBuilder,
  PermissionsBitField,
  type Client,
  type Guild,
} from 'discord.js';
import type { AdminPermissionRequest, AdminPermissionRequestType } from '@prisma/client';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';
import { getOrCreateAutoModConfig } from './autoModService.js';
import { roleGrantsAdministrator, isAdminLockBypassedCore } from '../../utils/adminLockPermissions.js';
import { resolveEventLogChannel } from '../../utils/logDispatch.js';
import { resolveGuildLocale, type BotLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

export { roleGrantsAdministrator, isAdminLockBypassedCore };

/**
 * Résout le bypass à partir d'un objet Guild réel. Un `actorId` null (ex:
 * appel MCP sans identité Discord fiable) n'est jamais bypassé.
 */
function isAdminLockBypassed(guild: Guild, actorId: string | null, securityRoleIds: string[]): boolean {
  if (!actorId) return false;
  if (actorId === guild.ownerId) return true;
  const member = guild.members.cache.get(actorId);
  const actorRoleIds = member ? [...member.roles.cache.keys()] : [];
  return isAdminLockBypassedCore(actorId, guild.ownerId, actorRoleIds, securityRoleIds);
}

// ============================================================================
// DEMANDE D'APPROBATION - création + fan-out (DM + salon + dashboard)
// ============================================================================

export type RequestedVia = 'SLASH_COMMAND' | 'MCP' | 'DASHBOARD';

export type GuardAdminGrantParams = {
  client: Client;
  guild: Guild;
  actorId: string | null;
  requestedByTag?: string;
  requestedVia: RequestedVia;
  type: AdminPermissionRequestType;
  permissionBits: bigint;
  targetRoleId?: string;
  targetRoleName?: string;
  targetMemberId?: string;
  pendingRoleCreatePayload?: Record<string, unknown>;
  requestReason?: string;
};

export type GuardAdminGrantResult = { blocked: false } | { blocked: true; requestId: string };

/**
 * Point de passage unique pour toute mutation bot-mediated pouvant accorder
 * ADMINISTRATOR. Si la permission demandée n'inclut pas Administrator, ou si
 * la fonctionnalité est désactivée, ou si l'acteur est bypass (owner / rôle
 * sécurité), retourne { blocked: false } et l'appelant applique la mutation
 * normalement. Sinon crée une demande d'approbation et retourne son ID.
 */
export async function guardAdminGrant(params: GuardAdminGrantParams): Promise<GuardAdminGrantResult> {
  if (!roleGrantsAdministrator(params.permissionBits)) return { blocked: false };

  const config = await getOrCreateAutoModConfig(params.guild.id);
  if (!config.adminLockEnabled) return { blocked: false };

  // Un appel MCP n'a pas d'identité Discord fiable : jamais de bypass.
  const bypassed =
    params.requestedVia !== 'MCP' && isAdminLockBypassed(params.guild, params.actorId, config.adminLockSecurityRoleIds);
  if (bypassed) return { blocked: false };

  const request = await prisma.adminPermissionRequest.create({
    data: {
      guildId: params.guild.id,
      type: params.type,
      targetRoleId: params.targetRoleId ?? null,
      targetRoleName: params.targetRoleName ?? null,
      targetMemberId: params.targetMemberId ?? null,
      requestedPermissionBits: params.permissionBits.toString(),
      pendingRoleCreatePayload: (params.pendingRoleCreatePayload ?? undefined) as Prisma.InputJsonValue | undefined,
      requestedByUserId: params.actorId ?? 'mcp',
      requestedByTag: params.requestedByTag ?? null,
      requestedVia: params.requestedVia,
      requestReason: params.requestReason ?? null,
    },
  });

  await notifyAdminLockRequest(params.client, params.guild, request, config).catch((err) => {
    logger.error('AdminLockService', 'Erreur lors de la notification de la demande admin-lock:', err);
  });

  return { blocked: true, requestId: request.id };
}

const TYPE_LABELS: Record<AdminPermissionRequestType, (locale: BotLocale) => string> = {
  ROLE_CREATE: (locale) => m.y1_adminlock_type_role_create({}, { locale }),
  ROLE_PERMISSION_EDIT: (locale) => m.y1_adminlock_type_permission_edit({}, { locale }),
  MEMBER_ROLE_GRANT: (locale) => m.y1_adminlock_type_member_grant({}, { locale }),
};

const STATUS_COLORS: Record<string, number> = {
  PENDING: 0xf59e0b,
  APPROVED: 0x22c55e,
  REJECTED: 0xef4444,
  EXPIRED: 0x7f1d1d,
};

function buildRequestEmbed(guild: Guild, request: AdminPermissionRequest, locale: BotLocale): EmbedBuilder {
  const perms = new PermissionsBitField(BigInt(request.requestedPermissionBits)).toArray();
  const lines = [
    m.y1_adminlock_line_type({ type: TYPE_LABELS[request.type](locale) }, { locale }),
    request.targetRoleName
      ? m.y1_adminlock_line_role({ role: `${request.targetRoleName}${request.targetRoleId ? ` (\`${request.targetRoleId}\`)` : ''}` }, { locale })
      : null,
    request.targetMemberId ? m.y1_adminlock_line_target({ userId: request.targetMemberId }, { locale }) : null,
    m.y1_adminlock_line_requested_by({
      who: request.requestedByUserId === 'mcp'
        ? m.y1_adminlock_mcp_agent({}, { locale })
        : `<@${request.requestedByUserId}>${request.requestedByTag ? ` (${request.requestedByTag})` : ''}`,
    }, { locale }),
    m.y1_adminlock_line_via({ via: request.requestedVia }, { locale }),
    request.requestReason ? m.y1_adminlock_line_reason({ reason: request.requestReason }, { locale }) : null,
    m.y1_adminlock_line_permissions({ permissions: perms.slice(0, 15).join(', ') }, { locale }),
  ].filter((l): l is NonNullable<typeof l> => Boolean(l)) as string[];

  if (request.status !== 'PENDING' && request.decidedByUserId) {
    lines.push(`${m.y1_adminlock_line_decision({ status: request.status, userId: request.decidedByUserId }, { locale })}${request.decisionReason ? ` - ${request.decisionReason}` : ''}`);
  }

  return new EmbedBuilder()
    .setTitle(m.y1_adminlock_request_title({}, { locale }))
    .setDescription(lines.join('\n'))
    .setColor(STATUS_COLORS[request.status] ?? 0xf59e0b)
    .setFooter({ text: m.y1_adminlock_request_footer({ id: request.id, guild: guild.name }, { locale }) })
    .setTimestamp(request.createdAt);
}

function buildRequestButtons(requestId: string, status: string, locale: BotLocale): ActionRowBuilder<ButtonBuilder>[] {
  const decided = status !== 'PENDING';
  const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder().setCustomId(`adminlock:approve:${requestId}`).setLabel(m.y1_adminlock_button_approve({}, { locale })).setEmoji('✅').setStyle(ButtonStyle.Success).setDisabled(decided),
    new ButtonBuilder().setCustomId(`adminlock:reject:${requestId}`).setLabel(m.y1_adminlock_button_reject({}, { locale })).setEmoji('❌').setStyle(ButtonStyle.Danger).setDisabled(decided),
  );
  return [row];
}

// Les messages DM (potentiellement plusieurs approbateurs) ne sont pas
// persistés en base - un redémarrage du bot entre l'envoi et la décision
// laisse des boutons DM obsolètes non désactivés, mais le guard atomique de
// decideAdminLockRequest empêche tout double-traitement.
const dmMessagesByRequestId = new Map<string, { userId: string; messageId: string }[]>();

async function resolveApprovers(guild: Guild, securityRoleIds: string[]) {
  const approvers = new Map<string, GuildMember>();
  const owner = await guild.members.fetch(guild.ownerId).catch(() => guild.members.cache.get(guild.ownerId) ?? null);
  if (owner) approvers.set(owner.id, owner);
  for (const roleId of securityRoleIds) {
    const role = guild.roles.cache.get(roleId);
    if (!role) continue;
    for (const member of role.members.values()) approvers.set(member.id, member);
  }
  return [...approvers.values()];
}

async function notifyAdminLockRequest(
  client: Client,
  guild: Guild,
  request: AdminPermissionRequest,
  config: { adminLockNotifyChannelId: string | null; adminLockSecurityRoleIds: string[] }
): Promise<void> {
  const locale = await resolveGuildLocale(guild.id, guild.preferredLocale);
  const embed = buildRequestEmbed(guild, request, locale);
  const components = buildRequestButtons(request.id, request.status, locale);

  const channel = await resolveEventLogChannel(guild, 'security_admin_lock', 'AdminLockService', {
    moduleChannelId: config.adminLockNotifyChannelId,
  });
  if (channel) {
    const message = await channel.send({ embeds: [embed], components }).catch(() => null);
    if (message) {
      await prisma.adminPermissionRequest
        .update({ where: { id: request.id }, data: { staffChannelId: channel.id, staffMessageId: message.id } })
        .catch(() => null);
    }
  }

  const approvers = await resolveApprovers(guild, config.adminLockSecurityRoleIds);
  const dmEntries: { userId: string; messageId: string }[] = [];
  for (const approver of approvers) {
    const message = (await approver.send({ embeds: [embed], components }).catch(() => null)) as { id: string } | null;
    if (message) dmEntries.push({ userId: approver.id, messageId: message.id });
  }
  if (dmEntries.length > 0) dmMessagesByRequestId.set(request.id, dmEntries);
}

async function refreshAdminLockSurfaces(client: Client, guild: Guild, request: AdminPermissionRequest): Promise<void> {
  const locale = await resolveGuildLocale(guild.id, guild.preferredLocale);
  const embed = buildRequestEmbed(guild, request, locale);
  const components = buildRequestButtons(request.id, request.status, locale);

  if (request.staffChannelId && request.staffMessageId) {
    const channel = guild.channels.cache.get(request.staffChannelId);
    if (channel?.isTextBased()) {
      const message = await channel.messages.fetch(request.staffMessageId).catch(() => null);
      await message?.edit({ embeds: [embed], components }).catch(() => null);
    }
  }

  const dmEntries = dmMessagesByRequestId.get(request.id) ?? [];
  for (const entry of dmEntries) {
    try {
      const user = await client.users.fetch(entry.userId);
      const dm = await user.createDM();
      const message = await dm.messages.fetch(entry.messageId).catch(() => null);
      await message?.edit({ embeds: [embed], components }).catch(() => null);
    } catch {
      // DM inaccessible entre-temps, tant pis
    }
  }
  dmMessagesByRequestId.delete(request.id);
}

/** Demande décidée par le serveur Rust : les boutons des messages déjà envoyés s'éteignent. */
export async function refreshDecidedAdminLockRequest(client: Client, guildId: string, requestId: string): Promise<void> {
  const request = await prisma.adminPermissionRequest.findFirst({ where: { id: requestId, guildId } });
  const guild = client.guilds.cache.get(guildId) ?? (await client.guilds.fetch(guildId).catch(() => null));
  if (request && guild) await refreshAdminLockSurfaces(client, guild, request);
}

// ============================================================================
// DÉTECTION NATIVE + AUTO-REVERT + ANTI-RAFALE
// (un seul listener GuildAuditLogEntryCreate couvre les deux, sans intent
// supplémentaire : RoleCreate/RoleUpdate/MemberRoleUpdate pour le revert,
// ChannelDelete/MemberBanAdd/MemberKick/RoleUpdate/WebhookCreate/InviteCreate
// pour l'anti-rafale)
