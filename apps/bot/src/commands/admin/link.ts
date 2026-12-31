import type { SlashCommandDefinition } from '../../commands.js';
import {
  SlashCommandBuilder,
  PermissionFlagsBits,
  ChannelType,
  InteractionContextType,
} from 'discord.js';
import { localized, localizedChoice } from '../../utils/i18n.js';
import type * as m from '../../lib/paraglide/messages.js';

const MODE_KEYS = {
  BOTH: 'lnk_choice_both',
  SEND_ONLY: 'lnk_choice_send_only',
  RECEIVE_ONLY: 'lnk_choice_receive_only',
} as const satisfies Record<string, keyof typeof m>;
const MODE_CHOICES = Object.entries(MODE_KEYS).map(([value, key]) => localizedChoice(key, value));

const RELAY_MODE_CHOICES = [
  localizedChoice('lnk_choice_webhook', 'WEBHOOK'),
  localizedChoice('lnk_choice_embed', 'EMBED'),
];

const TEXT_CHANNELS = [ChannelType.GuildText, ChannelType.GuildAnnouncement] as const;

const data = localized(new SlashCommandBuilder(), 'lnk')
  .setDefaultMemberPermissions(PermissionFlagsBits.Administrator)
  .setContexts(InteractionContextType.Guild)
  .addSubcommand((sub) =>
    localized(sub, 'lnk_invite')
      .addChannelOption((opt) =>
        localized(opt, 'lnk_opt_invite_channel').addChannelTypes(...TEXT_CHANNELS).setRequired(true))
      .addStringOption((opt) => localized(opt, 'lnk_opt_bridge'))
      .addStringOption((opt) =>
        localized(opt, 'lnk_opt_participation_invite').addChoices(...MODE_CHOICES))
      .addIntegerOption((opt) =>
        localized(opt, 'lnk_opt_uses').setMinValue(1).setMaxValue(25))
      .addStringOption((opt) =>
        localized(opt, 'lnk_opt_mode').addChoices(...RELAY_MODE_CHOICES))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_server_invite')),
  )
  .addSubcommand((sub) =>
    localized(sub, 'lnk_accept')
      .addStringOption((opt) => localized(opt, 'lnk_opt_code').setRequired(true))
      .addChannelOption((opt) =>
        localized(opt, 'lnk_opt_accept_channel').addChannelTypes(...TEXT_CHANNELS).setRequired(true)),
  )
  .addSubcommand((sub) =>
    localized(sub, 'lnk_channels')
      .addChannelOption((opt) =>
        localized(opt, 'lnk_opt_source_first').addChannelTypes(...TEXT_CHANNELS).setRequired(true))
      .addChannelOption((opt) =>
        localized(opt, 'lnk_opt_target_second').addChannelTypes(...TEXT_CHANNELS).setRequired(true))
      .addStringOption((opt) =>
        localized(opt, 'lnk_opt_participation_source').addChoices(...MODE_CHOICES))
      .addStringOption((opt) =>
        localized(opt, 'lnk_opt_mode').addChoices(...RELAY_MODE_CHOICES))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_update_topic'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_topic_link'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_threads_sync'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_polls_default')),
  )
  .addSubcommand((sub) =>
    localized(sub, 'lnk_direct')
      .addChannelOption((opt) =>
        localized(opt, 'lnk_opt_source_here').addChannelTypes(...TEXT_CHANNELS).setRequired(true))
      .addStringOption((opt) => localized(opt, 'lnk_opt_target_server').setRequired(true))
      .addStringOption((opt) => localized(opt, 'lnk_opt_target_channel_id').setRequired(true))
      .addStringOption((opt) => localized(opt, 'lnk_opt_bridge_name_optional'))
      .addStringOption((opt) =>
        localized(opt, 'lnk_opt_participation_here').addChoices(...MODE_CHOICES))
      .addStringOption((opt) =>
        localized(opt, 'lnk_opt_mode').addChoices(...RELAY_MODE_CHOICES))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_update_topic'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_topic_link'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_threads_sync'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_polls_default')),
  )
  .addSubcommand((sub) =>
    localized(sub, 'lnk_add')
      .addStringOption((opt) => localized(opt, 'lnk_opt_id').setRequired(true))
      .addStringOption((opt) => localized(opt, 'lnk_opt_server').setRequired(true))
      .addStringOption((opt) => localized(opt, 'lnk_opt_channel_id').setRequired(true))
      .addStringOption((opt) =>
        localized(opt, 'lnk_opt_participation_add').addChoices(...MODE_CHOICES))
      .addStringOption((opt) =>
        localized(opt, 'lnk_opt_mode').addChoices(...RELAY_MODE_CHOICES)),
  )
  .addSubcommand((sub) =>
    localized(sub, 'lnk_leave')
      .addStringOption((opt) => localized(opt, 'lnk_opt_id').setRequired(true))
      .addChannelOption((opt) =>
        localized(opt, 'lnk_opt_leave_channel').addChannelTypes(...TEXT_CHANNELS).setRequired(true)),
  )
  .addSubcommand((sub) => localized(sub, 'lnk_list'))
  .addSubcommand((sub) => localized(sub, 'lnk_status'))
  .addSubcommand((sub) =>
    localized(sub, 'lnk_remove')
      .addStringOption((opt) => localized(opt, 'lnk_opt_remove_id').setRequired(true)),
  )
  .addSubcommand((sub) =>
    localized(sub, 'lnk_config')
      .addStringOption((opt) => localized(opt, 'lnk_opt_id').setRequired(true))
      .addStringOption((opt) => localized(opt, 'lnk_opt_name'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_text'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_images'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_embeds'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_reactions'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_edits'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_deletes'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_active'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_threads'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_polls'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_pins'))
      .addBooleanOption((opt) => localized(opt, 'lnk_opt_auto_topic')),
  );

export const linkCommand = { data } satisfies SlashCommandDefinition;
