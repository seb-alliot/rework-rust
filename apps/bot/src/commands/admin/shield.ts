import { ChannelType, PermissionFlagsBits, SlashCommandBuilder } from 'discord.js';
import type { SlashCommandDefinition } from '../../commands.js';
import { SHIELD_LEVELS, type ShieldLevel } from '../../services/moderation/shieldService.js';

const LEVEL_CHOICES = ([5, 4, 3, 2, 1] as ShieldLevel[]).map((level) => ({
  name: `${SHIELD_LEVELS[level].emoji} ${level} - ${SHIELD_LEVELS[level].name}`,
  value: level,
}));

const data = new SlashCommandBuilder()
  .setName('shield')
  .setDescription('Danger level of the server, from 5 (all good) to 1 (disaster)')
  .setDescriptionLocalizations({ fr: 'Niveau de danger du serveur, de 5 (tout va bien) à 1 (catastrophe)' })
  .setDefaultMemberPermissions(PermissionFlagsBits.ManageGuild)
  .addSubcommand((sub) =>
    sub
      .setName('set')
      .setNameLocalizations({ fr: 'niveau' })
      .setDescription('Change the danger level: every level hardens the server')
      .setDescriptionLocalizations({ fr: 'Change le niveau : chaque niveau durcit le serveur' })
      .addIntegerOption((opt) =>
        opt
          .setName('level')
          .setNameLocalizations({ fr: 'niveau' })
          .setDescription('5 = all good, 1 = disaster')
          .setDescriptionLocalizations({ fr: '5 = tout va bien, 1 = catastrophe' })
          .setRequired(true)
          .addChoices(...LEVEL_CHOICES)))
  .addSubcommand((sub) =>
    sub
      .setName('panel')
      .setNameLocalizations({ fr: 'panneau' })
      .setDescription('Post the Shield panel in a staff-only channel')
      .setDescriptionLocalizations({ fr: 'Publie le panneau Shield dans un salon réservé à l\'équipe' })
      .addChannelOption((opt) =>
        opt
          .setName('channel')
          .setNameLocalizations({ fr: 'salon' })
          .setDescription('Staff-only channel (a voice channel posts in its text chat)')
          .setDescriptionLocalizations({ fr: 'Salon réservé à l\'équipe (un vocal publie dans son chat)' })
          .addChannelTypes(ChannelType.GuildText, ChannelType.GuildVoice, ChannelType.GuildAnnouncement)
          .setRequired(true)))
  .addSubcommand((sub) =>
    sub
      .setName('status')
      .setNameLocalizations({ fr: 'statut' })
      .setDescription('Current level and what it applies')
      .setDescriptionLocalizations({ fr: 'Niveau actuel et ce qu\'il applique' }));

export const shieldCommand: SlashCommandDefinition = { data, };
