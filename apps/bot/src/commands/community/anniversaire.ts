import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { localized } from '../../utils/i18n.js';

/**
 * Chaque sous-commande n'agit que sur la date de la personne qui l'utilise :
 * aucune ne prend de membre en option.
 */
const data = localized(new SlashCommandBuilder(), 'bday')
  .addSubcommand((sub) =>
    localized(sub, 'bday_set')
      .addIntegerOption((option) => localized(option, 'bday_opt_day').setMinValue(1).setMaxValue(31).setRequired(true))
      .addIntegerOption((option) => localized(option, 'bday_opt_month').setMinValue(1).setMaxValue(12).setRequired(true))
      // Facultative : sans elle, l'accord déjà donné reste, et une première date reste privée.
      // C'est aussi la seule façon de changer cet accord : il se règle avec la date.
      .addBooleanOption((option) => localized(option, 'bday_opt_visible').setRequired(false)))
  .addSubcommand((sub) => localized(sub, 'bday_remove'))
  .addSubcommand((sub) => localized(sub, 'bday_show'));

export const anniversaireCommand = { data, } satisfies SlashCommandDefinition;
