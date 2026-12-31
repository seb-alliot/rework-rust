import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder, PermissionFlagsBits, ChannelType } from 'discord.js';
import { localized, localizedChoice } from '../../utils/i18n.js';

const data = localized(new SlashCommandBuilder(), 'ssv')
  .setDefaultMemberPermissions(PermissionFlagsBits.Administrator)
  .addSubcommand((sub) =>
    localized(sub, 'ssv_setup')
      .addStringOption((opt) => localized(opt, 'ssv_opt_staff_server').setRequired(true))
      .addStringOption((opt) =>
        localized(opt, 'ssv_opt_mode')
          .setRequired(true)
          .addChoices(
            localizedChoice('ssv_choice_main_to_staff', 'MAIN_TO_STAFF'),
            localizedChoice('ssv_choice_staff_to_main', 'STAFF_TO_MAIN'),
            localizedChoice('ssv_choice_bidirectional', 'BIDIRECTIONAL'),
          ),
      )
      .addStringOption((opt) => localized(opt, 'ssv_opt_hierarchy'))
      .addRoleOption((opt) => localized(opt, 'ssv_opt_simple_role'))
      .addChannelOption((opt) => localized(opt, 'ssv_opt_main_log').addChannelTypes(ChannelType.GuildText))
      .addStringOption((opt) => localized(opt, 'ssv_opt_staff_log')),
  )
  .addSubcommand((sub) =>
    localized(sub, 'ssv_mapping')
      .addStringOption((opt) => localized(opt, 'ssv_opt_link_id').setRequired(true))
      .addRoleOption((opt) => localized(opt, 'ssv_opt_main_role'))
      .addStringOption((opt) => localized(opt, 'ssv_opt_staff_role'))
      .addStringOption((opt) => localized(opt, 'ssv_opt_staff_role_db')),
  )
  .addSubcommand((sub) =>
    localized(sub, 'ssv_unmap')
      .addStringOption((opt) => localized(opt, 'ssv_opt_mapping_id').setRequired(true)),
  )
  .addSubcommand((sub) => localized(sub, 'ssv_list'))
  .addSubcommand((sub) =>
    localized(sub, 'ssv_sync')
      .addStringOption((opt) => localized(opt, 'ssv_opt_sync_link').setRequired(true)),
  )
  .addSubcommand((sub) =>
    localized(sub, 'ssv_remove')
      .addStringOption((opt) => localized(opt, 'ssv_opt_remove_link').setRequired(true)),
  );

export const staffserverCommand = { data } satisfies SlashCommandDefinition;
