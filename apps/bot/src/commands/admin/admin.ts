import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder, PermissionFlagsBits } from 'discord.js';
import { localized, localizedChoice } from '../../utils/i18n.js';

const data = localized(new SlashCommandBuilder(), 'adm')
  .setDefaultMemberPermissions(PermissionFlagsBits.Administrator)
  .addSubcommand(sub => localized(sub, 'adm_info'));

data
  .addSubcommand(sub =>
    localized(sub, 'adm_releases_channel')
      .addChannelOption(option => localized(option, 'adm_opt_releases_channel').setRequired(true))
  )
  .addSubcommand(sub =>
    localized(sub, 'adm_stats')
      .addStringOption(option =>
        localized(option, 'adm_opt_type')
          .setRequired(true)
          .addChoices(
            localizedChoice('adm_choice_global', 'global'),
            localizedChoice('adm_choice_modules', 'modules'),
            localizedChoice('adm_choice_activation', 'activation'),
            localizedChoice('adm_choice_usage', 'usage'),
            localizedChoice('adm_choice_performance', 'performance'),
          )
      )
      .addIntegerOption(option =>
        localized(option, 'adm_opt_period').setRequired(false).setMinValue(1).setMaxValue(365)
      )
      // Filtre lu par les types `usage` et `performance`. Autocomplétion plutôt
      // que `addChoices` : Discord plafonne les choix à 25 et la liste des
      // modules Kotbo dépasse ce seuil.
      .addStringOption(option =>
        localized(option, 'adm_opt_module').setRequired(false).setAutocomplete(true)
      )
  )
  .addSubcommand(sub =>
    localized(sub, 'adm_rescan')
      .addBooleanOption(option => localized(option, 'adm_opt_force').setRequired(false))
  );

export const adminCommand = { data } satisfies SlashCommandDefinition;
