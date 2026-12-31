import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b2_stats');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addUserOption((option) =>
    option
      .setName('membre')
      .setDescription(m.b2_stats_opt_membre({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b2_stats_opt_membre({}, { locale: 'fr' }) })
      .setRequired(false),
  )
  .addIntegerOption((option) =>
    option
      .setName('periode')
      .setDescription(m.b2_stats_opt_periode({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b2_stats_opt_periode({}, { locale: 'fr' }) })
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

export const statsCommand = { data, } satisfies SlashCommandDefinition;
