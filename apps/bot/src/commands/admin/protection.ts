import { SlashCommandBuilder, ChannelType, PermissionFlagsBits } from 'discord.js';
import type { SlashCommandDefinition } from '../../commands.js';
import { localized, localizedChoice } from '../../utils/i18n.js';

const LOCKDOWN_SCOPE_CHOICES = [
  localizedChoice('prot_choice_scope_channel', 'channel'),
  localizedChoice('prot_choice_scope_category', 'category'),
  localizedChoice('prot_choice_scope_server', 'server'),
];

const LOCKDOWN_CHANNEL_TYPES = [
  ChannelType.GuildText,
  ChannelType.GuildAnnouncement,
  ChannelType.GuildVoice,
  ChannelType.GuildStageVoice,
  ChannelType.GuildForum,
  ChannelType.GuildMedia,
  ChannelType.GuildCategory,
] as const;

const data = localized(new SlashCommandBuilder(), 'prot')
  .setDefaultMemberPermissions(PermissionFlagsBits.Administrator)
  .addSubcommandGroup((group) =>
    localized(group, 'prot_captcha')
      .addSubcommand((sub) =>
        localized(sub, 'prot_captcha_enable')
          .addChannelOption((opt) =>
            localized(opt, 'prot_opt_captcha_channel').addChannelTypes(ChannelType.GuildText).setRequired(true))
          .addRoleOption((opt) =>
            localized(opt, 'prot_opt_captcha_role').setRequired(true))
          .addIntegerOption((opt) =>
            localized(opt, 'prot_opt_captcha_timeout').setMinValue(2).setMaxValue(1440))
          .addIntegerOption((opt) =>
            localized(opt, 'prot_opt_captcha_attempts').setMinValue(1).setMaxValue(10))
          .addStringOption((opt) =>
            localized(opt, 'prot_opt_captcha_penalty').addChoices(
              localizedChoice('prot_choice_kick', 'KICK'),
              localizedChoice('prot_choice_ban', 'BAN'),
            ))
          .addChannelOption((opt) =>
            localized(opt, 'prot_opt_captcha_logs').addChannelTypes(ChannelType.GuildText)))
      .addSubcommand((sub) => localized(sub, 'prot_captcha_disable')))
  .addSubcommandGroup((group) =>
    localized(group, 'prot_antiraid')
      .addSubcommand((sub) =>
        localized(sub, 'prot_antiraid_enable')
          .addIntegerOption((opt) =>
            localized(opt, 'prot_opt_threshold').setMinValue(3).setMaxValue(100))
          .addIntegerOption((opt) =>
            localized(opt, 'prot_opt_window').setMinValue(10).setMaxValue(600))
          .addStringOption((opt) =>
            localized(opt, 'prot_opt_raid_action').addChoices(
              localizedChoice('prot_choice_lock', 'LOCK'),
              localizedChoice('prot_choice_captcha', 'CAPTCHA'),
              localizedChoice('prot_choice_autokick', 'KICK'),
            ))
          .addChannelOption((opt) =>
            localized(opt, 'prot_opt_raid_alerts').addChannelTypes(ChannelType.GuildText))
          .addIntegerOption((opt) =>
            localized(opt, 'prot_opt_raid_duration').setMinValue(5).setMaxValue(1440)))
      .addSubcommand((sub) => localized(sub, 'prot_antiraid_disable')))
  .addSubcommandGroup((group) =>
    localized(group, 'prot_raidmode')
      .addSubcommand((sub) => localized(sub, 'prot_raidmode_on'))
      .addSubcommand((sub) => localized(sub, 'prot_raidmode_off')))
  .addSubcommandGroup((group) =>
    localized(group, 'prot_joinlock')
      .addSubcommand((sub) =>
        localized(sub, 'prot_joinlock_on')
          .addIntegerOption((opt) =>
            localized(opt, 'prot_opt_hours').setMinValue(1).setMaxValue(720)))
      .addSubcommand((sub) => localized(sub, 'prot_joinlock_off')))
  .addSubcommandGroup((group) =>
    localized(group, 'prot_dmlock')
      .addSubcommand((sub) =>
        localized(sub, 'prot_dmlock_on')
          .addIntegerOption((opt) =>
            localized(opt, 'prot_opt_hours').setMinValue(1).setMaxValue(720)))
      .addSubcommand((sub) => localized(sub, 'prot_dmlock_off')))
  .addSubcommandGroup((group) =>
    localized(group, 'prot_reports')
      .addSubcommand((sub) =>
        localized(sub, 'prot_reports_enable')
          .addChannelOption((opt) =>
            localized(opt, 'prot_opt_reports_channel').addChannelTypes(ChannelType.GuildText).setRequired(true))
          .addIntegerOption((opt) =>
            localized(opt, 'prot_opt_cooldown').setMinValue(0).setMaxValue(3600))
          .addBooleanOption((opt) =>
            localized(opt, 'prot_opt_anonymous')))
      .addSubcommand((sub) => localized(sub, 'prot_reports_disable')))
  .addSubcommandGroup((group) =>
    localized(group, 'prot_tagrole')
      .addSubcommand((sub) =>
        localized(sub, 'prot_tagrole_enable')
          .addRoleOption((opt) => localized(opt, 'prot_opt_tag_role').setRequired(true)))
      .addSubcommand((sub) => localized(sub, 'prot_tagrole_disable'))
      .addSubcommand((sub) => localized(sub, 'prot_tagrole_rescan')))
  .addSubcommandGroup((group) =>
    localized(group, 'prot_scam')
      .addSubcommand((sub) =>
        localized(sub, 'prot_scam_enable')
          .addStringOption((opt) =>
            localized(opt, 'prot_opt_scam_action').addChoices(
              localizedChoice('prot_choice_delete', 'DELETE'),
              localizedChoice('prot_choice_delete_warn', 'DELETE_AND_WARN'),
              localizedChoice('prot_choice_delete_timeout', 'DELETE_AND_TIMEOUT'),
              localizedChoice('prot_choice_delete_ban', 'DELETE_AND_BAN'),
            ))
          .addChannelOption((opt) =>
            localized(opt, 'prot_opt_alerts').addChannelTypes(ChannelType.GuildText))
          .addBooleanOption((opt) =>
            localized(opt, 'prot_opt_images')))
      .addSubcommand((sub) => localized(sub, 'prot_scam_disable')))
  .addSubcommandGroup((group) =>
    localized(group, 'prot_invites')
      .addSubcommand((sub) =>
        localized(sub, 'prot_invites_enable')
          .addBooleanOption((opt) =>
            localized(opt, 'prot_opt_single_use'))
          .addBooleanOption((opt) =>
            localized(opt, 'prot_opt_validation'))
          .addIntegerOption((opt) =>
            localized(opt, 'prot_opt_spam_threshold').setMinValue(2).setMaxValue(50))
          .addIntegerOption((opt) =>
            localized(opt, 'prot_opt_spam_window').setMinValue(10).setMaxValue(3600))
          .addChannelOption((opt) =>
            localized(opt, 'prot_opt_invite_alerts').addChannelTypes(ChannelType.GuildText))
          .addRoleOption((opt) =>
            localized(opt, 'prot_opt_exempt_role')))
      .addSubcommand((sub) => localized(sub, 'prot_invites_disable'))
      .addSubcommand((sub) =>
        localized(sub, 'prot_invites_emergency')
          .addBooleanOption((opt) =>
            localized(opt, 'prot_opt_active').setRequired(true))))
  .addSubcommandGroup((group) =>
    localized(group, 'prot_lockdown')
      .addSubcommand((sub) =>
        localized(sub, 'prot_lockdown_on')
          .addStringOption((opt) =>
            localized(opt, 'prot_opt_scope_lock').addChoices(...LOCKDOWN_SCOPE_CHOICES))
          .addChannelOption((opt) =>
            localized(opt, 'prot_opt_lock_channel').addChannelTypes(...LOCKDOWN_CHANNEL_TYPES))
          .addStringOption((opt) =>
            localized(opt, 'prot_opt_reason').setMaxLength(300))
          .addBooleanOption((opt) =>
            localized(opt, 'prot_opt_silent_lock')))
      .addSubcommand((sub) =>
        localized(sub, 'prot_lockdown_off')
          .addStringOption((opt) =>
            localized(opt, 'prot_opt_scope_unlock').addChoices(...LOCKDOWN_SCOPE_CHOICES))
          .addChannelOption((opt) =>
            localized(opt, 'prot_opt_lock_channel').addChannelTypes(...LOCKDOWN_CHANNEL_TYPES))
          .addBooleanOption((opt) =>
            localized(opt, 'prot_opt_silent_unlock'))))
  .addSubcommandGroup((group) =>
    localized(group, 'prot_jail')
      .addSubcommand((sub) =>
        localized(sub, 'prot_jail_setup')
          .addBooleanOption((opt) =>
            localized(opt, 'prot_opt_jail_channel'))))
  .addSubcommand((sub) => localized(sub, 'prot_status'));

export const protectionCommand: SlashCommandDefinition = { data, };
