import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('c5_profile');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addUserOption((option) =>
    option
      .setName('membre')
      .setDescription(m.c5_profile_opt_membre({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c5_profile_opt_membre({}, { locale: 'fr' }) })
      .setRequired(false),
  )
  .addStringOption((option) =>
    option
      .setName('style')
      .setDescription(m.c5_profile_opt_style({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c5_profile_opt_style({}, { locale: 'fr' }) })
      .setRequired(false)
      .addChoices(
        {
          name: m.c5_profile_choice_card({}, { locale: 'en' }),
          name_localizations: { fr: m.c5_profile_choice_card({}, { locale: 'fr' }) },
          value: 'card',
        },
        {
          name: m.c5_profile_choice_detail({}, { locale: 'en' }),
          name_localizations: { fr: m.c5_profile_choice_detail({}, { locale: 'fr' }) },
          value: 'detail',
        },
      ),
  );

export const profileCommand = { data } satisfies SlashCommandDefinition;
