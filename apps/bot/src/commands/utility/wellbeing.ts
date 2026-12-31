import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { localized } from '../../utils/i18n.js';

const REPORTER_REPLY_MAX = 500;

const data = localized(new SlashCommandBuilder(), 'wbc')
  .addSubcommand((sub) =>
    localized(sub, 'wbc_report')
      .addBooleanOption((option) => localized(option, 'wbc_opt_anonymous').setRequired(false)))
  .addSubcommand((sub) => localized(sub, 'wbc_resources'))
  .addSubcommand((sub) =>
    localized(sub, 'wbc_track')
      .addStringOption((option) => localized(option, 'wbc_opt_code').setRequired(true).setMinLength(10).setMaxLength(14)))
  .addSubcommand((sub) =>
    localized(sub, 'wbc_reply')
      .addStringOption((option) => localized(option, 'wbc_opt_code').setRequired(true).setMinLength(10).setMaxLength(14))
      .addStringOption((option) => localized(option, 'wbc_opt_message').setRequired(true).setMaxLength(REPORTER_REPLY_MAX)));

export const wellbeingCommand = { data } satisfies SlashCommandDefinition;
