/**
 * shieldService.ts - Shield, le niveau d'alerte du serveur.
 *
 * Cinq niveaux, du 5 (« Tout va bien ») au 1 (« Catastrophe »). Chaque niveau
 * applique un ensemble de mesures, cumulatives en descendant :
 *
 *   5  vérification Discord moyenne
 *   4  captcha activé s'il est configuré, sinon vérification élevée
 *   3  vérification maximale, captcha pour tous les arrivants, MP fermés
 *   2  + captcha gelé (les arrivants attendent) ; sans captcha, mode raid
 *   1  + verrouillage du serveur (@everyone ne peut plus écrire ni parler)
 *
 * Le niveau ne change jamais seul. Shield mémorise ce qu'il a lui-même activé
 * (shieldState) : remonter vers 5 ne défait que ça, jamais ce que le staff
 * avait activé à la main avant l'alerte.
 */

import {
  ActionRowBuilder,
  ButtonBuilder,
  ButtonStyle,
  ChannelType,
  EmbedBuilder,
  PermissionFlagsBits,
  type Guild,
  type GuildBasedChannel,
  type GuildTextBasedChannel,
} from 'discord.js';
import { getRaidProtectionConfig, upsertRaidProtectionConfig } from './raidProtectionService.js';
import * as m from '../../lib/paraglide/messages.js';
import { resolveGuildLocale, type BotLocale } from '../../utils/i18n.js';

export type ShieldLevel = 1 | 2 | 3 | 4 | 5;

type ShieldLevelMeta = { name: string; emoji: string; color: number; summary: string };

/** Nom, emoji, couleur et résumé d'un niveau Shield dans la langue demandée. */
export function shieldLevelMeta(level: ShieldLevel, locale: BotLocale): ShieldLevelMeta {
  switch (level) {
    case 5: return { name: m.x8_shield_l5_name({}, { locale }), emoji: '🔵', color: 0x3b82f6, summary: m.x8_shield_l5_summary({}, { locale }) };
    case 4: return { name: m.x8_shield_l4_name({}, { locale }), emoji: '🟢', color: 0x22c55e, summary: m.x8_shield_l4_summary({}, { locale }) };
    case 3: return { name: m.x8_shield_l3_name({}, { locale }), emoji: '🟡', color: 0xeab308, summary: m.x8_shield_l3_summary({}, { locale }) };
    case 2: return { name: m.x8_shield_l2_name({}, { locale }), emoji: '🔴', color: 0xef4444, summary: m.x8_shield_l2_summary({}, { locale }) };
    case 1: return { name: m.x8_shield_l1_name({}, { locale }), emoji: '⚪', color: 0xf5f5f5, summary: m.x8_shield_l1_summary({}, { locale }) };
  }
}

/** Version française, conservée pour les appelants qui n'ont pas encore de langue. */
export const SHIELD_LEVELS: Record<ShieldLevel, ShieldLevelMeta> = {
  5: shieldLevelMeta(5, 'fr'),
  4: shieldLevelMeta(4, 'fr'),
  3: shieldLevelMeta(3, 'fr'),
  2: shieldLevelMeta(2, 'fr'),
  1: shieldLevelMeta(1, 'fr'),
};

export function isShieldLevel(value: unknown): value is ShieldLevel {
  return typeof value === 'number' && Number.isInteger(value) && value >= 1 && value <= 5;
}

// ── Panneau et salon de statut ──────────────────────────────────────────────

export function buildShieldPanel(level: ShieldLevel, locale: BotLocale) {
  const meta = shieldLevelMeta(level, locale);
  const legend = ([5, 4, 3, 2, 1] as ShieldLevel[])
    .map((l) => {
      const lm = shieldLevelMeta(l, locale);
      return `${lm.emoji} **Shield ${l}** · ${lm.name}${l === level ? ' ◀' : ''}\n${lm.summary}`;
    })
    .join('\n\n');
  const embed = new EmbedBuilder()
    .setColor(meta.color)
    .setTitle(m.x8_shield_panel_title({ emoji: meta.emoji, level, name: meta.name }, { locale }))
    .setDescription(m.x8_shield_panel_desc({ legend }, { locale }))
    .setFooter({ text: m.x8_shield_panel_footer({}, { locale }) });
  const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
    ([5, 4, 3, 2, 1] as ShieldLevel[]).map((l) =>
      new ButtonBuilder()
        .setCustomId(`shield:set:${l}`)
        .setLabel(`${l}`)
        .setEmoji(shieldLevelMeta(l, locale).emoji)
        .setStyle(l === level ? ButtonStyle.Primary : l <= 2 ? ButtonStyle.Danger : ButtonStyle.Secondary)
        .setDisabled(l === level)
    )
  );
  return { embeds: [embed], components: [row] };
}

/** Un salon de panneau ne doit pas être visible de tout le serveur. */
export function isStaffOnlyChannel(channel: GuildBasedChannel): boolean {
  return !channel.permissionsFor(channel.guild.roles.everyone)?.has(PermissionFlagsBits.ViewChannel);
}

export async function postShieldPanel(guild: Guild, channelId: string): Promise<{ ok: true; messageId: string } | { ok: false; reason: string }> {
  const locale = await resolveGuildLocale(guild.id, guild.preferredLocale);
  const channel = await guild.channels.fetch(channelId).catch(() => null);
  if (!channel || !channel.isTextBased() || !('send' in channel)) return { ok: false, reason: m.x8_shield_post_no_channel({}, { locale }) };
  if (!isStaffOnlyChannel(channel)) return { ok: false, reason: m.x8_shield_post_public_channel({}, { locale }) };
  const config = await getRaidProtectionConfig(guild.id);
  const level = (isShieldLevel(config?.shieldLevel) ? config!.shieldLevel : 5) as ShieldLevel;

  // L'ancien panneau est retiré : deux panneaux se contrediraient.
  if (config?.shieldPanelChannelId && config.shieldPanelMessageId) {
    const old = await guild.channels.fetch(config.shieldPanelChannelId).catch(() => null);
    if (old?.isTextBased()) await old.messages.delete(config.shieldPanelMessageId).catch(() => null);
  }
  const message = await (channel as GuildTextBasedChannel).send(buildShieldPanel(level, locale)).catch(() => null);
  if (!message) return { ok: false, reason: m.x8_shield_post_cannot_write({}, { locale }) };
  await upsertRaidProtectionConfig(guild.id, { shieldPanelChannelId: channel.id, shieldPanelMessageId: message.id });
  return { ok: true, messageId: message.id };
}

/** Crée un salon #shield invisible pour @everyone, à ouvrir ensuite aux rôles de l'équipe. */
export async function createShieldPanelChannel(guild: Guild): Promise<string> {
  const locale = await resolveGuildLocale(guild.id, guild.preferredLocale);
  const channel = await guild.channels.create({
    name: 'shield',
    type: ChannelType.GuildText,
    topic: m.x8_shield_panel_channel_topic({}, { locale }),
    permissionOverwrites: [
      { id: guild.roles.everyone.id, deny: [PermissionFlagsBits.ViewChannel] },
      { id: guild.members.me!.id, allow: [PermissionFlagsBits.ViewChannel, PermissionFlagsBits.SendMessages, PermissionFlagsBits.EmbedLinks] },
    ],
    reason: m.x8_shield_panel_channel_reason({}, { locale }),
  });
  return channel.id;
}
