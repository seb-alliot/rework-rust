import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b2_rps');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addStringOption(option =>
    option
      .setName('choix')
      .setDescription(m.b2_rps_opt_choix({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b2_rps_opt_choix({}, { locale: 'fr' }) })
      .setRequired(true)
      .addChoices(
        {
          name: m.b2_rps_choice_pierre({}, { locale: 'en' }),
          name_localizations: { fr: m.b2_rps_choice_pierre({}, { locale: 'fr' }) },
          value: 'pierre',
        },
        {
          name: m.b2_rps_choice_feuille({}, { locale: 'en' }),
          name_localizations: { fr: m.b2_rps_choice_feuille({}, { locale: 'fr' }) },
          value: 'feuille',
        },
        {
          name: m.b2_rps_choice_ciseaux({}, { locale: 'en' }),
          name_localizations: { fr: m.b2_rps_choice_ciseaux({}, { locale: 'fr' }) },
          value: 'ciseaux',
        },
      )
  )
  .addIntegerOption(option =>
    option
      .setName('mise')
      .setDescription(m.b2_rps_opt_mise({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b2_rps_opt_mise({}, { locale: 'fr' }) })
      .setRequired(true)
      .setMinValue(1)
  );

export const rpsCommand = { data, } satisfies SlashCommandDefinition;
