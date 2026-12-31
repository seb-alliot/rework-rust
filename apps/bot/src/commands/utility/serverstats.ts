import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('c6_serverstats');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addIntegerOption((option) =>
    option
      .setName('periode')
      .setDescription(m.c6_serverstats_opt_periode({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c6_serverstats_opt_periode({}, { locale: 'fr' }) })
      .setRequired(false)
      .addChoices(
        {
          name: m.c6_period_choice_7({}, { locale: 'en' }),
          name_localizations: { fr: m.c6_period_choice_7({}, { locale: 'fr' }) },
          value: 7,
        },
        {
          name: m.c6_period_choice_30({}, { locale: 'en' }),
          name_localizations: { fr: m.c6_period_choice_30({}, { locale: 'fr' }) },
          value: 30,
        },
        {
          name: m.c6_period_choice_90({}, { locale: 'en' }),
          name_localizations: { fr: m.c6_period_choice_90({}, { locale: 'fr' }) },
          value: 90,
        },
      ),
  );

export const serverstatsCommand = { data, } satisfies SlashCommandDefinition;
