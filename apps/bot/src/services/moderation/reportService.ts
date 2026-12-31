/**
 * Signalements des membres, regroupés en incidents.
 *
 * Plusieurs signalements contre le même membre rejoignent un incident ouvert
 * (selon `reportsGrouping`). Chaque incident a un message dans le salon staff
 * et, si activé, un fil : carte du membre, un en-tête par signalement et le
 * contexte du salon (messages supprimés compris quand le journal des messages
 * est actif). Le staff l'accepte ou le refuse d'un geste ; une sanction du
 * membre le ferme d'elle-même. Les membres du rôle de confiance peuvent poser
 * un timeout préventif de 24 h, réécrit si l'incident est accepté et levé s'il
 * est refusé. Les signalants refusés trop souvent sont marqués, bloqués ou
 * sanctionnés selon `reportsAbuseAction`.
 */
import {
  EmbedBuilder,
  type Client,
  type Guild,
  type GuildTextBasedChannel,
} from 'discord.js';
import type { RaidProtectionConfig, ReportIncident } from '@prisma/client';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';
import { COLORS, truncate } from '../../utils/embeds.js';
import { resolveGuildLocale, type BotLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';
import { notify } from '../notifications/notifyService.js';
import { getRaidProtectionConfig } from './raidProtectionService.js';
import {
  ABUSE_ACTIONS,
  NOTIFY_LEVELS,
  REFUSAL_NOTE_MAX,
  cleanReason,
  pickOne,
  reporterAbuseVerdict,
} from './reportIncidentPolicy.js';

/** Préfixe des raisons de timeout préventif : la fermeture auto et le modlog public l'ignorent. */
export const PREVENTIVE_REASON_PREFIX = '[Signalement]';

// `${guildId}:${userId}` -> timestamp du dernier report
const ABUSE_TIMEOUT_MS = 3600 * 1000;

type Outcome = 'ACCEPTED' | 'REFUSED' | 'CLOSED';

const CATEGORY_LABEL: Record<string, (locale: BotLocale) => string> = {
  MESSAGE: (locale) => m.rpi_cat_message({}, { locale }),
  PROFILE: (locale) => m.rpi_cat_profile({}, { locale }),
  VOICE: (locale) => m.rpi_cat_voice({}, { locale }),
  DM: (locale) => m.rpi_cat_dm({}, { locale }),
  SCAM: (locale) => m.rpi_cat_scam({}, { locale }),
  OTHER: (locale) => m.rpi_cat_other({}, { locale }),
};

export function categoryLabel(category: string, locale: BotLocale): string {
  return (CATEGORY_LABEL[category] ?? CATEGORY_LABEL.OTHER!)(locale);
}

async function buildIncidentEmbed(incident: ReportIncident, anonymous: boolean, locale: BotLocale): Promise<EmbedBuilder> {
  const [reports, flagged] = await Promise.all([
    prisma.memberReport.findMany({ where: { incidentId: incident.id }, orderBy: { createdAt: 'desc' }, take: 25 }),
    prisma.reportReporterFlag.findMany({ where: { guildId: incident.guildId }, select: { userId: true } }),
  ]);
  const flaggedIds = new Set(flagged.map((f) => f.userId));
  const reporters = [...new Set(reports.map((r) => r.reporterId))];
  const reporterText = anonymous
    ? m.rpi_anonymous({ count: reporters.length }, { locale })
    : reporters.slice(0, 10).map((id) => `<@${id}>${flaggedIds.has(id) ? ' ⚠️' : ''}`).join(', ');

  const embed = new EmbedBuilder()
    .setColor(incident.urgent ? COLORS.danger : COLORS.warning)
    .setTitle(m.rpi_incident_title({ count: reports.length }, { locale }))
    .addFields(
      { name: m.rpi_field_target({}, { locale }), value: `<@${incident.targetId}> (\`${incident.targetId}\`)`, inline: true },
      { name: m.rpi_field_reporters({}, { locale }), value: reporterText || '-', inline: true },
      {
        name: m.rpi_field_reasons({}, { locale }),
        value: truncate(reports.slice(0, 5).map((r) => `• **${categoryLabel(r.category, locale)}** : ${truncate(r.reason, 180)}`).join('\n'), 1024) || '-',
      },
    )
    .setFooter({ text: `Incident ${incident.id}` })
    .setTimestamp(incident.createdAt);

  if (incident.urgent) embed.setDescription(m.rpi_urgent_banner({}, { locale }));
  if (incident.preventiveSanctionId) embed.addFields({ name: m.rpi_field_preventive({}, { locale }), value: m.rpi_preventive_applied({}, { locale }) });
  if (!anonymous && reporters.some((id) => flaggedIds.has(id))) embed.addFields({ name: '⚠️', value: m.rpi_flagged_note({}, { locale }) });

  const withMessage = reports.find((r) => r.messageId && r.channelId);
  if (withMessage) {
    embed.addFields({
      name: m.rpi_field_message({}, { locale }),
      value: `[${m.rpi_jump({}, { locale })}](https://discord.com/channels/${incident.guildId}/${withMessage.channelId}/${withMessage.messageId})${withMessage.messageContent ? `\n>>> ${truncate(withMessage.messageContent, 400)}` : ''}`,
    });
  }
  return embed;
}

async function fetchTextChannel(guild: Guild, channelId: string | null): Promise<GuildTextBasedChannel | null> {
  if (!channelId) return null;
  const channel = await guild.channels.fetch(channelId).catch(() => null);
  return channel?.isTextBased() ? channel : null;
}

/**
 * Traite un incident : accepté ou refusé par le staff, ou fermé par une
 * sanction du membre. Rend null si l'incident n'était plus ouvert.
 */
export async function settleIncident(params: {
  client: Client;
  guildId: string;
  incidentId: string;
  outcome: Outcome;
  moderator: { id: string; tag: string };
  note?: string | null;
  sanctionId?: string;
}): Promise<ReportIncident | null> {
  const { client, guildId, incidentId, outcome, moderator } = params;
  const note = params.note ? cleanReason(params.note, REFUSAL_NOTE_MAX) : null;
  const now = new Date();

  // Transition gardée par le statut : deux modérateurs qui cliquent ensemble ne traitent qu'une fois.
  const claimed = await prisma.reportIncident.updateMany({
    where: { id: incidentId, guildId, status: 'OPEN' },
    data: { status: outcome, handledById: moderator.id, handledAt: now, note, closedBySanctionId: params.sanctionId ?? null },
  });
  if (claimed.count === 0) return null;
  const incident = (await prisma.reportIncident.findUnique({ where: { id: incidentId } }))!;
  const accepted = outcome !== 'REFUSED';

  await prisma.memberReport.updateMany({
    where: { incidentId, status: 'PENDING' },
    data: { status: accepted ? 'RESOLVED' : 'DISMISSED', handledById: moderator.id, handledAt: now },
  });

  const guild = client.guilds.cache.get(guildId) ?? (await client.guilds.fetch(guildId).catch(() => null));
  const config = await getRaidProtectionConfig(guildId);
  const locale = await resolveGuildLocale(guildId, guild?.preferredLocale);

  if (incident.preventiveSanctionId) {
    await settlePreventive(client, guild, incident, accepted, moderator, locale).catch((err) => logger.warn('Reports', `Sanction préventive ${incident.preventiveSanctionId}: ${String(err)}`));
  }
  if (guild) await freezeIncidentMessage(guild, incident, config?.reportsAnonymous ?? false, locale).catch(() => null);

  const reporters = await prisma.memberReport.findMany({ where: { incidentId }, distinct: ['reporterId'], select: { reporterId: true } });
  const level = pickOne(NOTIFY_LEVELS, config?.reportsNotifyReporter, 'VERDICT');
  if (level !== 'OFF') {
    const message = reporterNotice(level, accepted, note, guild?.name ?? guildId, locale);
    await Promise.allSettled(
      reporters.map(({ reporterId }) =>
        notify({
          guildId,
          userId: reporterId,
          kind: 'moderation.report_update',
          title: m.rpi_dm_title({}, { locale }),
          message,
          severity: 'INFO',
        }),
      ),
    );
  }

  if (!accepted && guild && config) {
    for (const { reporterId } of reporters) {
      await checkReporterAbuse(client, guild, config, reporterId).catch((err) => logger.warn('Reports', `Contrôle du signalant ${reporterId}: ${String(err)}`));
    }
  }

  return incident;
}

export function reporterNotice(level: string, accepted: boolean, note: string | null, guildName: string, locale: BotLocale): string {
  if (level === 'HANDLED') return m.rpi_dm_handled({ guild: guildName }, { locale });
  const verdict = accepted ? m.rpi_dm_accepted({ guild: guildName }, { locale }) : m.rpi_dm_refused({ guild: guildName }, { locale });
  return level === 'DETAILED' && !accepted && note ? `${verdict}\n${m.rpi_dm_note({ note }, { locale })}` : verdict;
}

async function settlePreventive(
  client: Client | null,
  guild: Guild | null,
  incident: ReportIncident,
  accepted: boolean,
  moderator: { id: string; tag: string },
  locale: BotLocale,
): Promise<void> {
  const sanctionId = incident.preventiveSanctionId!;
  const sanction = await prisma.sanction.findUnique({ where: { id: sanctionId } });
  if (!sanction) return;
  if (accepted) {
    // Réécrite : elle devient la sanction du modérateur qui a validé l'incident,
    // et rejoint alors le modlog public qu'elle avait sauté.
    const updated = await prisma.sanction.update({
      where: { id: sanctionId },
      data: {
        moderatorUserId: moderator.id,
        moderatorTag: moderator.tag,
        reason: sanction.reason.replace(PREVENTIVE_REASON_PREFIX, m.rpi_preventive_confirmed({}, { locale })).slice(0, 1000),
      },
    });
    if (client) {
      const { publishModlogEntry } = await import('./modTransparencyService.js');
      await publishModlogEntry(client, {
        guildId: updated.guildId,
        targetId: updated.targetUserId,
        targetTag: updated.targetTag ?? '',
        moderatorId: updated.moderatorUserId,
        moderatorTag: updated.moderatorTag ?? '',
        type: updated.type,
        reason: updated.reason,
        duration: updated.durationSeconds,
      }).catch(() => null);
    }
    return;
  }
  const member = guild ? await guild.members.fetch(incident.targetId).catch(() => null) : null;
  if (member?.isCommunicationDisabled()) await member.timeout(null, m.rpi_preventive_lifted({}, { locale })).catch(() => null);
  await prisma.sanction.update({
    where: { id: sanctionId },
    data: {
      status: 'RESOLVED',
      resolvedAt: new Date(),
      nextActionAt: null,
      resolutionNote: m.rpi_preventive_lifted({}, { locale }),
      archivedAt: new Date(),
      archivedByUserId: moderator.id,
      archiveReason: m.rpi_preventive_lifted({}, { locale }),
    },
  });
}

async function freezeIncidentMessage(guild: Guild, incident: ReportIncident, anonymous: boolean, locale: BotLocale): Promise<void> {
  const verdict =
    incident.status === 'ACCEPTED'
      ? m.rpi_verdict_accepted({ mod: `<@${incident.handledById}>` }, { locale })
      : incident.status === 'REFUSED'
        ? m.rpi_verdict_refused({ mod: `<@${incident.handledById}>` }, { locale })
        : m.rpi_verdict_closed({ mod: `<@${incident.handledById}>` }, { locale });
  const text = incident.note ? `${verdict}\n> ${truncate(incident.note, 500)}` : verdict;

  const channel = await fetchTextChannel(guild, incident.channelId);
  const message = channel && incident.messageId ? await channel.messages.fetch(incident.messageId).catch(() => null) : null;
  if (message) {
    const embed = (await buildIncidentEmbed(incident, anonymous, locale))
      .setColor(incident.status === 'REFUSED' ? COLORS.dark : COLORS.success)
      .addFields({ name: m.rpi_field_decision({}, { locale }), value: text });
    await message.edit({ embeds: [embed], components: [] }).catch(() => null);
  }
  const thread = await fetchTextChannel(guild, incident.threadId);
  if (thread?.isThread()) {
    await thread.send({ content: text, allowedMentions: { parse: [] } }).catch(() => null);
    await thread.setArchived(true).catch(() => null);
  }
}

/** Après un refus : marque, bloque ou sanctionne le signalant selon le réglage du serveur. */
async function checkReporterAbuse(client: Client, guild: Guild, config: RaidProtectionConfig, reporterId: string): Promise<void> {
  const action = pickOne(ABUSE_ACTIONS, config.reportsAbuseAction, 'OFF');
  if (action === 'OFF') return;
  const since = new Date(Date.now() - Math.max(1, config.reportsAbuseWindowDays) * 24 * 3600 * 1000);
  const refused = await prisma.memberReport.count({ where: { guildId: guild.id, reporterId, status: 'DISMISSED', handledAt: { gte: since } } });
  const verdict = reporterAbuseVerdict(action, config.reportsAbuseThreshold, refused);
  if (!verdict.act) return;

  await prisma.reportReporterFlag.upsert({
    where: { guildId_userId: { guildId: guild.id, userId: reporterId } },
    create: { guildId: guild.id, userId: reporterId, blocked: verdict.block, refused },
    update: { blocked: verdict.block || undefined, refused, flaggedAt: new Date() },
  });
  if (!verdict.sanction || !client.user) return;

  const locale = await resolveGuildLocale(guild.id, guild.preferredLocale);
  const reason = m.rpi_abuse_reason({ count: refused }, { locale });
  const moderator = { id: client.user.id, tag: client.user.tag };
  const user = await client.users.fetch(reporterId).catch(() => null);
  const target = { id: reporterId, tag: user?.tag ?? reporterId };
  const { registerWarnSanction, registerTimeoutSanction } = await import('./sanctionService.js');
  if (verdict.sanction === 'WARN') {
    await registerWarnSanction({ guildId: guild.id, target, moderator, reason, client });
    return;
  }
  const member = await guild.members.fetch(reporterId).catch(() => null);
  if (member?.moderatable) await registerTimeoutSanction({ guildId: guild.id, target, moderator, reason, durationMs: ABUSE_TIMEOUT_MS, member, client });
}

/**
 * Une sanction (hors timeout préventif) ferme les incidents ouverts contre le
 * membre : le staff a tranché, les signalants sont prévenus.
 */
export async function closeIncidentsOnSanction(
  client: Client,
  payload: { guildId: string; targetId: string; moderatorId: string; moderatorTag: string; reason: string | null; sanctionId: string | null },
): Promise<void> {
  if (payload.reason?.startsWith(PREVENTIVE_REASON_PREFIX)) return;
  const open = await prisma.reportIncident.findMany({ where: { guildId: payload.guildId, targetId: payload.targetId, status: 'OPEN' }, select: { id: true } });
  for (const { id } of open) {
    await settleIncident({
      client,
      guildId: payload.guildId,
      incidentId: id,
      outcome: 'CLOSED',
      moderator: { id: payload.moderatorId, tag: payload.moderatorTag },
      sanctionId: payload.sanctionId ?? undefined,
    });
  }
}
