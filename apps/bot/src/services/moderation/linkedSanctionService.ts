/**
 * Sanctions de groupe sur les comptes liés.
 *
 * Une sanction prononcée sur un compte est recopiée sur ses comptes liés. Les
 * copies portent `groupId` = id de la sanction d'origine, qui le porte aussi :
 * le groupe se lit, se lève, s'archive et se supprime d'un coup.
 *
 * Garde-fous contre les boucles : une copie est enregistrée avec `isSync`, qui
 * coupe toute nouvelle propagation, et chaque compte ne reçoit qu'une copie par
 * groupe. La levée d'un groupe ne touche que ce qui est encore actif, et un
 * verrou mémoire évite qu'elle se relance sur ses propres effets (débannir une
 * copie redéclenche l'événement de débannissement).
 */

import { SanctionStatus, SanctionType, type Sanction } from '@prisma/client';
import {
  ActionRowBuilder,
  ButtonBuilder,
  ButtonStyle,
  EmbedBuilder,
  PermissionFlagsBits,
  type Client,
  type Guild,
} from 'discord.js';
import prisma from '../../utils/db.js';
import { cache } from '../../utils/cache.js';
import { logger } from '../../utils/logger.js';
import { resolveEventLogChannel } from '../../utils/logDispatch.js';
import { resolveGuildLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';
import { broadcastDashboardStateChange } from '../../api/shared/sharding.js';
import * as altAccountService from './altAccountService.js';
import * as sanctionService from './sanctionService.js';
import {
  isJailConfigured,
} from './jailService.js';
import { liftOnDiscord } from './sanctionLift.js';
import { parseLinkedSanctionSettings, propagationKeyOf, type LinkedSanctionSettings } from './linkedSanctionSettings.js';

const SETTINGS_TTL_S = 60;

export async function getLinkedSanctionSettings(guildId: string): Promise<LinkedSanctionSettings> {
  return cache.wrap(`guild:${guildId}:linked_sanction_settings`, SETTINGS_TTL_S, async () => {
    const row = await prisma.dashboardFeatureConfig.findUnique({
      where: { guildId_featureKey: { guildId, featureKey: 'double_accounts' } },
      select: { metadata: true },
    }).catch(() => null);
    return parseLinkedSanctionSettings(row?.metadata ?? null);
  });
}

export async function invalidateLinkedCaches(guildId: string): Promise<void> {
  await cache.delete(`guild:${guildId}:linked_sanction_settings`).catch(() => null);
}

// ── Application d'une copie ─────────────────────────────────────────────────

type Actor = { id: string; tag: string };

/** Marque la sanction comme origine de son groupe et rend la clé. */
async function ensureGroupKey(lead: Sanction): Promise<string> {
  const key = lead.groupId ?? lead.id;
  if (!lead.groupId) {
    await prisma.sanction.update({ where: { id: lead.id }, data: { groupId: key } }).catch((error) => {
      logger.warn('LinkedSanctions', `Clé de groupe non posée sur ${lead.id}: ${String(error)}`);
    });
  }
  return key;
}

function remainingMs(lead: Sanction): number | null {
  if (!lead.expiresAt) return null;
  return lead.expiresAt.getTime() - Date.now();
}

/**
 * Recopie `lead` sur `userId`, une seule fois par groupe. Rend la copie, ou
 * null si rien n'a été appliqué (déjà sanctionné dans ce groupe, membre absent
 * pour une sanction qui le demande, sanction déjà échue).
 */
export async function applyGroupSanction(params: {
  guild: Guild;
  lead: Sanction;
  userId: string;
  reason: string;
  moderator?: Actor;
  evidenceLinks?: string[];
}): Promise<Sanction | null> {
  const { guild, lead, userId } = params;
  if (userId === lead.targetUserId) return null;

  const groupId = await ensureGroupKey(lead);
  const already = await prisma.sanction.findFirst({
    where: { guildId: guild.id, targetUserId: userId, groupId },
    select: { id: true },
  });
  if (already) return null;

  const member = await guild.members.fetch(userId).catch(() => null);
  const target = { id: userId, tag: member?.user.tag ?? `Utilisateur inconnu (${userId})` };
  const moderator = params.moderator ?? { id: lead.moderatorUserId, tag: lead.moderatorTag ?? lead.moderatorUserId };
  const common = { guildId: guild.id, target, moderator, reason: params.reason, evidenceLinks: params.evidenceLinks, isSync: true, groupId };
  const left = remainingMs(lead);
  if (left !== null && left <= 0) return null;

  // On ne sanctionne pas plus haut que soi : Discord refuserait de toute façon.
  if (member && (member.permissions.has(PermissionFlagsBits.Administrator) || member.id === guild.ownerId)) return null;

  switch (lead.type) {
    case SanctionType.WARN:
      return sanctionService.registerWarnSanction({ ...common, weight: lead.weight });

    case SanctionType.KICK:
      if (!member) return null;
      await member.kick(params.reason).catch(() => null);
      return sanctionService.registerKickSanction(common);

    case SanctionType.BAN:
    case SanctionType.TEMP_BAN:
      // Un compte absent se bannit aussi par son id : il ne pourra pas revenir.
      await guild.members.ban(userId, { reason: params.reason }).catch(() => null);
      return sanctionService.registerBanSanction({ ...common, temporaryDurationMs: lead.type === SanctionType.TEMP_BAN ? left ?? undefined : undefined });

    case SanctionType.SOFTBAN:
      if (!member) return null;
      await guild.members.ban(userId, { deleteMessageSeconds: 7 * 24 * 3600, reason: params.reason }).catch(() => null);
      await guild.members.unban(userId, params.reason).catch(() => null);
      return sanctionService.registerSoftbanSanction(common);

    case SanctionType.TIMEOUT:
      // Absent : la copie sera posée à son arrivée (sanctionOnJoin / mode Piège).
      if (!member || !left) return null;
      return sanctionService.registerTimeoutSanction({ ...common, durationMs: left, member });

    case SanctionType.JAIL:
      if (!member || !(await isJailConfigured(guild))) return null;
      return sanctionService.registerJailSanction({ ...common, durationMs: left, member, source: 'LINKED_ACCOUNT' });
  }
  return null;
}

/**
 * Recopie une sanction qui vient d'être prononcée sur tous les comptes liés de
 * sa cible, si le type est activé. Ne fait rien pour une copie : seule une
 * origine se propage.
 */
export async function propagateToLinkedAccounts(params: {
  client: Client;
  sanction: Sanction;
  evidenceLinks?: string[];
}): Promise<void> {
  const { client, sanction } = params;
  if (sanction.groupId && sanction.groupId !== sanction.id) return;

  const key = propagationKeyOf(sanction.type);
  if (!key) return;
  const settings = await getLinkedSanctionSettings(sanction.guildId);
  if (!settings.propagate[key]) return;

  const linkedIds = await altAccountService.getAllLinkedUserIds(sanction.guildId, sanction.targetUserId);
  const others = linkedIds.filter((id) => id !== sanction.targetUserId);
  if (others.length === 0) return;

  const guild = client.guilds.cache.get(sanction.guildId) ?? (await client.guilds.fetch(sanction.guildId).catch(() => null));
  if (!guild) return;

  const reason = `[Comptes liés] ${sanction.reason}`;
  const touched: string[] = [];
  const pending: string[] = [];
  for (const userId of others) {
    try {
      const copy = await applyGroupSanction({ guild, lead: sanction, userId, reason, evidenceLinks: params.evidenceLinks });
      if (copy) touched.push(userId);
      else pending.push(userId);
    } catch (error) {
      logger.error('LinkedSanctions', `Copie de la sanction ${sanction.id} sur ${userId} impossible:`, error);
      pending.push(userId);
    }
  }

  broadcastDashboardStateChange(sanction.guildId, 'sanctions_updated');
  const tags = await Promise.all(touched.map(async (id) => (await client.users.fetch(id).catch(() => null))?.tag ?? id));
  await sanctionService.notifyStaffOfSyncedSanction(sanction.guildId, sanction, tags).catch((error) => {
    logger.warn('LinkedSanctions', `Alerte du staff impossible (${sanction.id}): ${String(error)}`);
  });
  await postGroupLog(guild, sanction, touched, pending).catch((error) => {
    logger.warn('LinkedSanctions', `Journal de propagation impossible (${sanction.id}): ${String(error)}`);
  });
}

// ── Levée d'un groupe ───────────────────────────────────────────────────────

const lifting = new Set<string>();

/**
 * Lève toutes les sanctions encore actives d'un groupe : débannit, retire les
 * timeouts, sort de Jail. Idempotente : relancée, elle ne trouve plus rien. Un
 * compte dont la levée échoue garde sa sanction active, à reprendre plus tard.
 * Retourne le nombre de comptes dont la sanction a été levée.
 */
export async function liftSanctionGroup(client: Client, guildId: string, groupId: string, note: string): Promise<number> {
  const lockKey = `${guildId}:${groupId}`;
  if (lifting.has(lockKey)) return 0;
  lifting.add(lockKey);
  try {
    const members = await prisma.sanction.findMany({ where: { guildId, groupId } });
    if (members.length === 0) return 0;

    const guild = client.guilds.cache.get(guildId) ?? (await client.guilds.fetch(guildId));
    let lifted = 0;
    const settled: string[] = [];
    for (const s of members) {
      const isBan = s.type === SanctionType.BAN || s.type === SanctionType.TEMP_BAN;
      try {
        // Un bannissement définitif est clos dès qu'il est posé : on le lève quel que soit son statut.
        if ((isBan || s.status === SanctionStatus.ACTIVE) && await liftOnDiscord(client, guild, s, note)) lifted++;
        settled.push(s.id);
      } catch (error) {
        logger.warn('LinkedSanctions', `Levée de ${s.id} impossible, sanction laissée en l'état: ${String(error)}`);
      }
    }

    await prisma.sanction.updateMany({
      where: { id: { in: settled }, status: SanctionStatus.ACTIVE },
      data: { status: SanctionStatus.RESOLVED, resolvedAt: new Date(), nextActionAt: null, resolutionNote: note },
    });
    broadcastDashboardStateChange(guildId, 'sanctions_updated');
    return lifted;
  } finally {
    lifting.delete(lockKey);
  }
}

// ── Journal ─────────────────────────────────────────────────────────────────

export function linkedAccountsButton(userId: string, label: string): ActionRowBuilder<ButtonBuilder> {
  return new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder().setCustomId(`dc_group:${userId}`).setLabel(label).setStyle(ButtonStyle.Secondary),
  );
}

async function postGroupLog(
  guild: Guild,
  lead: Sanction,
  touched: string[],
  pending: string[],
): Promise<void> {
  if (touched.length === 0 && pending.length === 0) return;
  const channel = await resolveEventLogChannel(guild, 'alt_sanction', 'LinkedSanctions');
  if (!channel) return;
  const locale = await resolveGuildLocale(guild.id);
  const title = m.ls_log_title_propagated({ type: lead.type }, { locale });

  const embed = new EmbedBuilder()
    .setColor(0x6366f1)
    .setTitle(title)
    .addFields(
      { name: m.ls_log_origin({}, { locale }), value: `<@${lead.targetUserId}> (${lead.targetUserId})`, inline: false },
      { name: m.ls_log_reason({}, { locale }), value: lead.reason.slice(0, 1000) || '-', inline: false },
    )
    .setTimestamp();
  if (touched.length) {
    embed.addFields({ name: m.ls_log_sanctioned({}, { locale }), value: touched.map((id) => `<@${id}> (${id})`).join('\n').slice(0, 1024) });
  }
  if (pending.length) {
    embed.addFields({ name: m.ls_log_pending({}, { locale }), value: pending.map((id) => `<@${id}> (${id})`).join('\n').slice(0, 1024) });
  }

  await channel.send({
    embeds: [embed],
    components: [linkedAccountsButton(lead.targetUserId, m.ls_btn_linked_accounts({}, { locale }))],
    allowedMentions: { parse: [] },
  }).catch(() => null);
}
