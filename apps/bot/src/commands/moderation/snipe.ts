/** `/snipe` : sa déclaration. Le bot Rust y répond. */
import type { SlashCommandDefinition } from '../../commands.js';
import { ChannelType, PermissionFlagsBits, SlashCommandBuilder } from 'discord.js';
import { localized, localizedChoice } from '../../utils/i18n.js';

const data = localized(new SlashCommandBuilder(), 'mt_snipe')
  .setDefaultMemberPermissions(PermissionFlagsBits.ManageMessages)
  .addStringOption((opt) =>
    localized(opt, 'mt_snipe_opt_type').addChoices(
      localizedChoice('mt_snipe_choice_deleted', 'deleted'),
      localizedChoice('mt_snipe_choice_edited', 'edited'),
    ),
  )
  .addChannelOption((opt) =>
    localized(opt, 'mt_snipe_opt_channel').addChannelTypes(
      ChannelType.GuildText,
      ChannelType.GuildAnnouncement,
      ChannelType.GuildVoice,
      ChannelType.PublicThread,
      ChannelType.PrivateThread,
      ChannelType.AnnouncementThread,
    ),
  );

export const snipeCommand = { data, } satisfies SlashCommandDefinition;
