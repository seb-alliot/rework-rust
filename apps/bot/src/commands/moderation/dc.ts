import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { localized } from '../../utils/i18n.js';

const data = localized(new SlashCommandBuilder(), 'dc')
  .addSubcommand((sub) =>
    localized(sub, 'dc_link')
      .addUserOption((opt) => localized(opt, 'dc_opt_account1').setRequired(true))
      .addUserOption((opt) => localized(opt, 'dc_opt_account2').setRequired(true))
      .addStringOption((opt) => localized(opt, 'dc_opt_reason').setRequired(false))
  )
  .addSubcommand((sub) =>
    localized(sub, 'dc_list')
      .addUserOption((opt) => localized(opt, 'dc_opt_target').setRequired(true))
  )
  .addSubcommand((sub) =>
    localized(sub, 'dc_report')
      .addUserOption((opt) => localized(opt, 'dc_opt_main').setRequired(true))
  )
  .addSubcommand((sub) =>
    localized(sub, 'dc_main')
      .addUserOption((opt) => localized(opt, 'dc_opt_account').setRequired(true))
  )
  .addSubcommand((sub) =>
    localized(sub, 'dc_unlink')
      .addUserOption((opt) => localized(opt, 'dc_opt_account1').setRequired(true))
      .addUserOption((opt) => localized(opt, 'dc_opt_account2').setRequired(true))
  )
  .addSubcommand((sub) =>
    localized(sub, 'dc_scan')
      .addIntegerOption((opt) => localized(opt, 'dc_opt_days').setMinValue(1).setMaxValue(30).setRequired(false))
  )
  .addSubcommand((sub) =>
    localized(sub, 'dc_rescan')
      .addIntegerOption((opt) => localized(opt, 'dc_opt_days').setMinValue(1).setMaxValue(30).setRequired(false))
  );

export const dcCommand = { data } satisfies SlashCommandDefinition;
