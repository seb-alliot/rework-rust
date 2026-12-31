/**
 * Affichage Discord du raid : annonce, barre de progression et bilan.
 *
 * Le message d'annonce est réécrit par le cycle, une fois par minute, et non à chaque
 * assaut : une équipe de vingt personnes qui frappent ensemble produirait autant d'éditions
 * en quelques secondes, et Discord finirait par les refuser. Une minute de retard sur une
 * barre de progression ne se voit pas ; un message figé par une limite de débit, si.
 */

import {
  ActionRowBuilder,
  ButtonBuilder,
  ButtonStyle,
  EmbedBuilder,
  type Client,
} from 'discord.js';
import prisma from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';
import { COLORS, joinFieldEntries } from '../../../utils/embeds.js';
import { resolveGuildLocale, type BotLocale } from '../../../utils/i18n.js';
import * as m from '../../../lib/paraglide/messages.js';

export const RAID_ATTACK_BUTTON = 'rpg_raid_attack';

const BAR_WIDTH = 14;

/** Durée après l'ouverture pendant laquelle une annonce manquée est retentée. */
const ANNOUNCE_RETRY_MS = 10 * 60 * 1000;

/** Ce que l'affichage a besoin de savoir d'une équipe engagée. */
export type RpgRaidTeamLike = {
  teamName: string;
  remainingHealth: number;
  totalHealth: number;
};

type RaidLike = {
  id: string;
  guildId: string;
  bossName: string;
  bossEmoji: string;
  bossLevel: number;
  opensAt: Date;
  closesAt: Date;
  assaultsPerMember: number;
  energyCost: number;
  announceChannelId: string | null;
  announceMessageId: string | null;
};

/** Barre de progression en caractères pleins : lisible partout, sans emoji à charger. */
export function healthBar(remaining: number, total: number): string {
  const share = total > 0 ? Math.max(0, Math.min(1, remaining / total)) : 0;
  const filled = Math.round(share * BAR_WIDTH);
  return `${'█'.repeat(filled)}${'░'.repeat(BAR_WIDTH - filled)}`;
}

/** Une ligne par équipe, sans jamais dépasser la valeur d'un champ. */
function teamLines(teams: RpgRaidTeamLike[], locale: BotLocale): string {
  const lines = teams.map((team) => {
    if (team.remainingHealth <= 0) {
      return m.rpg_raid_team_defeated({ name: team.teamName }, { locale });
    }
    return m.rpg_raid_team_line({
      name: team.teamName,
      bar: healthBar(team.remainingHealth, team.totalHealth),
      remaining: team.remainingHealth.toLocaleString('fr-FR'),
      total: team.totalHealth.toLocaleString('fr-FR'),
    }, { locale });
  });

  // Un serveur à vingt clans dépassait la limite du champ, et l'annonce n'était alors plus
  // rafraîchie du tout : Discord refuse le message entier, pas seulement le champ.
  return joinFieldEntries(lines, { more: (count) => m.rpg_raid_teams_more({ count }, { locale }) });
}

export function buildRaidEmbed(raid: RaidLike, teams: RpgRaidTeamLike[], locale: BotLocale): EmbedBuilder {
  const closesUnix = Math.floor(raid.closesAt.getTime() / 1000);

  return new EmbedBuilder()
    .setTitle(m.rpg_raid_announce_title({}, { locale }))
    .setDescription(m.rpg_raid_announce_desc({
      emoji: raid.bossEmoji,
      boss: raid.bossName,
      level: raid.bossLevel,
      closes: `<t:${closesUnix}:R>`,
    }, { locale }))
    .addFields(
      {
        name: m.rpg_raid_field_teams({}, { locale }),
        value: teams.length > 0 ? teamLines(teams, locale) : m.rpg_raid_no_teams({}, { locale }),
      },
      {
        name: m.rpg_raid_field_rules({}, { locale }),
        value: m.rpg_raid_rules({ assaults: raid.assaultsPerMember, energy: raid.energyCost }, { locale }),
      },
    )
    .setColor(COLORS.danger);
}

function attackRow(locale: BotLocale): ActionRowBuilder<ButtonBuilder> {
  return new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder()
      .setCustomId(RAID_ATTACK_BUTTON)
      .setLabel(m.rpg_raid_button_attack({}, { locale }))
      .setEmoji('⚔️')
      .setStyle(ButtonStyle.Danger),
  );
}

/**
 * Rouvre le droit d'annoncer après un envoi manqué, mais pas indéfiniment.
 *
 * Le marquage précède l'envoi pour qu'un salon définitivement fermé ne fasse pas tenter une
 * publication par minute pendant toute la fenêtre. Une panne passagère - Discord qui tousse,
 * le bot qui redémarre au mauvais moment - ne doit pas pour autant coûter le raid de la
 * semaine : on retente le temps du rattrapage, puis on renonce pour de bon.
 */
async function allowAnnounceRetry(raid: RaidLike): Promise<void> {
  if (Date.now() - raid.opensAt.getTime() >= ANNOUNCE_RETRY_MS) return;

  await prisma.rpgRaid.updateMany({
    where: { id: raid.id, status: 'OPEN', announceMessageId: null },
    data: { announcedAt: null },
  });
}

/**
 * Publie l'annonce d'ouverture.
 *
 * Le marquage précède l'envoi, pour ne jamais republier à chaque minute si l'envoi échoue
 * en boucle ; `allowAnnounceRetry` rouvre ce marquage le temps d'un rattrapage, l'annonce
 * portant le seul bouton d'assaut du raid.
 */
export async function announceOpenRaid(client: Client, raid: RaidLike, announce: string, roleId: string | null): Promise<void> {
  if (announce === 'NONE' || !raid.announceChannelId) return;

  const marked = await prisma.rpgRaid.updateMany({
    where: { id: raid.id, announcedAt: null },
    data: { announcedAt: new Date() },
  });
  if (marked.count === 0) return;

  const channel = await client.channels.fetch(raid.announceChannelId).catch(() => null);
  if (!channel?.isTextBased() || !channel.isSendable()) {
    logger.warn('RpgRaid', `Salon d'annonce injoignable pour ${raid.guildId}.`);
    await allowAnnounceRetry(raid);
    return;
  }

  const locale: BotLocale = await resolveGuildLocale(raid.guildId);
  const mention = announce === 'CHANNEL_ROLE' && roleId ? `<@&${roleId}>` : undefined;

  const message = await channel.send({
    content: mention,
    embeds: [buildRaidEmbed(raid, [], locale)],
    components: [attackRow(locale)],
    allowedMentions: mention && roleId ? { roles: [roleId] } : { parse: [] },
  }).catch((error: unknown) => {
    logger.error('RpgRaid', `Annonce impossible pour ${raid.guildId}:`, error);
    return null;
  });

  if (!message) {
    await allowAnnounceRetry(raid);
    return;
  }

  await prisma.rpgRaid.update({ where: { id: raid.id }, data: { announceMessageId: message.id } });
}
