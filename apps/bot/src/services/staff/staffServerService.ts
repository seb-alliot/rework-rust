import {
  type Client,
  EmbedBuilder,
  TextChannel,
} from 'discord.js';
import prisma from '../../utils/db.js';
import * as m from '../../lib/paraglide/messages.js';
import { resolveGuildLocale } from '../../utils/i18n.js';
import { COLORS } from '../../utils/embeds.js';
import { cache } from '../../utils/cache.js';
import type { StaffServerLink, StaffServerRoleMapping } from '@prisma/client';

type StaffServerLinkWithMappings = StaffServerLink & {
  roleMappings: StaffServerRoleMapping[];
};

// ── Cache ───────────────────────────────────────────────────

function staffLinksCacheKey(guildId: string) {
  return `staffserverlinks:${guildId}`;
}

export async function getStaffLinksForGuild(guildId: string): Promise<StaffServerLinkWithMappings[]> {
  const key = staffLinksCacheKey(guildId);
  const cached = await cache.get<StaffServerLinkWithMappings[]>(key);
  if (cached) return cached;

  const links = await prisma.staffServerLink.findMany({
    where: {
      enabled: true,
      OR: [{ mainGuildId: guildId }, { staffGuildId: guildId }],
    },
    include: { roleMappings: true },
  });

  if (links.length > 0) {
    await cache.set(key, links, 120);
  }
  return links;
}

const ssLocale = (guild: { id: string; preferredLocale?: string | null } | null | undefined, id?: string) =>
  resolveGuildLocale(guild?.id ?? id, guild?.preferredLocale);

/**
 * Un serveur est considéré "serveur staff" s'il apparaît comme staffGuildId dans au moins
 * un StaffServerLink actif - détection implicite, sans champ de type dédié sur Guild.
 */
export async function isStaffServerGuild(guildId: string): Promise<boolean> {
  const count = await prisma.staffServerLink.count({
    where: { staffGuildId: guildId, enabled: true },
  });
  return count > 0;
}

// ── Notifications cross-serveur vers le serveur staff ──────

export type StaffNotifyKind = 'modlog' | 'sanctionReport' | 'internalReport' | 'recruitment' | 'offboarding' | 'onboardingInvite';

const NOTIFY_KIND_TO_FIELD: Record<StaffNotifyKind, keyof StaffServerLink> = {
  modlog: 'modlogMirrorChannelId',
  sanctionReport: 'sanctionReportChannelId',
  internalReport: 'internalReportChannelId',
  recruitment: 'recruitmentAlertChannelId',
  offboarding: 'offboardingAlertChannelId',
  onboardingInvite: 'onboardingInviteChannelId',
};

/**
 * Partie pure de la résolution : sélectionne le premier lien actif côté serveur principal
 * dont le salon correspondant au kind est configuré. Testable sans Discord.
 */
export function resolveStaffNotifyChannelId(
  links: StaffServerLink[],
  mainGuildId: string,
  kind: StaffNotifyKind,
): { staffGuildId: string; channelId: string } | null {
  const field = NOTIFY_KIND_TO_FIELD[kind];
  for (const link of links) {
    if (!link.enabled || link.mainGuildId !== mainGuildId) continue;
    const channelId = link[field];
    if (typeof channelId === 'string' && channelId) {
      return { staffGuildId: link.staffGuildId, channelId };
    }
  }
  return null;
}

/**
 * Résout le salon texte configuré sur le serveur STAFF lié au serveur principal donné.
 * Retourne null si pas de lien actif, champ non configuré, ou salon introuvable/hors du staff.
 */
export async function getStaffServerNotifyChannel(
  client: Client,
  mainGuildId: string,
  kind: StaffNotifyKind,
): Promise<TextChannel | null> {
  const links = await getStaffLinksForGuild(mainGuildId);
  const resolved = resolveStaffNotifyChannelId(links, mainGuildId, kind);
  if (!resolved) return null;

  const channel = await client.channels.fetch(resolved.channelId).catch(() => null);
  if (!(channel instanceof TextChannel)) return null;
  if (channel.guildId !== resolved.staffGuildId) return null;

  return channel;
}

/** Copie un rapport interne sur le salon dédié du serveur staff lié (rien si pas de lien ou de salon). */
export async function mirrorInternalReportToStaffServer(
  client: Client,
  mainGuildId: string,
  report: { title?: string | null; category: string; content: string; targetName: string; authorName: string },
): Promise<void> {
  const channel = await getStaffServerNotifyChannel(client, mainGuildId, 'internalReport');
  if (!channel) return;

  const mainGuildName = client.guilds.cache.get(mainGuildId)?.name ?? mainGuildId;
  const locale = await ssLocale(client.guilds.cache.get(mainGuildId), mainGuildId);
  const embed = new EmbedBuilder()
    .setTitle(m.x9_ss_report_title({ target: report.targetName }, { locale }))
    .setDescription(`${report.title ? `**${report.title}**\n` : ''}${report.content}`.slice(0, 4000))
    .setColor(COLORS.warning)
    .addFields({ name: m.x9_ss_report_category({}, { locale }), value: report.category, inline: true }, { name: m.x9_ss_report_author({}, { locale }), value: report.authorName, inline: true })
    .setFooter({ text: m.x9_ss_from_guild({ name: mainGuildName }, { locale }) })
    .setTimestamp();

  await channel.send({ embeds: [embed], allowedMentions: { parse: [] } }).catch(() => null);
}
