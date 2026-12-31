import type { SlashCommandDefinition } from '../../commands.js';
import { ChannelType, SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata, localized, localizedChoice } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b5_invites');
const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand(sub =>
    sub
      .setName('stats')
      .setDescription(m.b5_invites_stats_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_invites_stats_desc({}, { locale: 'fr' }) })
      .addUserOption(option =>
        option.setName('membre').setDescription(m.b5_invites_opt_member({}, { locale: 'en' })).setDescriptionLocalizations({ fr: m.b5_invites_opt_member({}, { locale: 'fr' }) }).setRequired(false)
      )
  )
  .addSubcommand(sub =>
    sub
      .setName('leaderboard')
      .setDescription(m.b5_invites_leaderboard_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_invites_leaderboard_desc({}, { locale: 'fr' }) })
      .addBooleanOption(option =>
        option
          .setName('sans_suspectes')
          .setDescription(m.b5_invites_opt_genuine({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_invites_opt_genuine({}, { locale: 'fr' }) }))
  )
  .addSubcommand(sub =>
    localized(sub, 'b5_invites_create')
      .addStringOption(o => localized(o, 'b5_invites_opt_expires').setAutocomplete(true))
      .addIntegerOption(o => localized(o, 'b5_invites_opt_max_uses').setMinValue(0).setMaxValue(100).setAutocomplete(true))
      .addChannelOption(o => localized(o, 'b5_invites_opt_channel')
        .addChannelTypes(ChannelType.GuildText, ChannelType.GuildAnnouncement, ChannelType.GuildVoice, ChannelType.GuildStageVoice, ChannelType.GuildForum))
      .addBooleanOption(o => localized(o, 'b5_invites_opt_temporary'))
      .addRoleOption(o => localized(o, 'b5_invites_opt_role'))
      .addRoleOption(o => localized(o, 'b5_invites_opt_role2'))
      .addRoleOption(o => localized(o, 'b5_invites_opt_role3'))
      .addStringOption(o => localized(o, 'b5_invites_opt_users').setMaxLength(4000))
      .addAttachmentOption(o => localized(o, 'b5_invites_opt_users_file'))
  )
  .addSubcommand(sub =>
    localized(sub, 'b5_invites_info')
      .addStringOption(o => localized(o, 'b5_invites_opt_code').setRequired(true).setMaxLength(100))
  )
  .addSubcommand(sub =>
    localized(sub, 'b5_invites_overview')
      .addStringOption(o => localized(o, 'b5_invites_opt_sort')
        .addChoices(localizedChoice('b5_invites_sort_invited', 'invited'), localizedChoice('b5_invites_sort_created', 'created')))
  );

export const invitesCommand = { data, } satisfies SlashCommandDefinition;
