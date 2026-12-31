import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('c2_evaluations');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand((sub) =>
    sub.setName('me')
      .setDescription(m.c2_evaluations_sub_me_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c2_evaluations_sub_me_desc({}, { locale: 'fr' }) }))
  .addSubcommand((sub) =>
    sub.setName('check')
      .setDescription(m.c2_evaluations_sub_check_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c2_evaluations_sub_check_desc({}, { locale: 'fr' }) })
      .addUserOption((opt) => opt.setName('membre')
        .setDescription(m.c2_evaluations_opt_membre_desc({}, { locale: 'en' }))
        .setDescriptionLocalizations({ fr: m.c2_evaluations_opt_membre_desc({}, { locale: 'fr' }) })
        .setRequired(true)))
  .addSubcommand((sub) =>
    sub.setName('generate')
      .setDescription(m.c2_evaluations_sub_generate_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c2_evaluations_sub_generate_desc({}, { locale: 'fr' }) })
      .addUserOption((opt) => opt.setName('membre')
        .setDescription(m.c2_evaluations_opt_membre_desc({}, { locale: 'en' }))
        .setDescriptionLocalizations({ fr: m.c2_evaluations_opt_membre_desc({}, { locale: 'fr' }) })
        .setRequired(true))
      .addIntegerOption((opt) => opt.setName('periode')
        .setDescription(m.c2_evaluations_opt_periode_desc({}, { locale: 'en' }))
        .setDescriptionLocalizations({ fr: m.c2_evaluations_opt_periode_desc({}, { locale: 'fr' }) })
        .setMinValue(7).setMaxValue(90)))
  .addSubcommand((sub) =>
    sub.setName('overview')
      .setDescription(m.c2_evaluations_sub_overview_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c2_evaluations_sub_overview_desc({}, { locale: 'fr' }) }));

export const evaluationsCommand = { data } satisfies SlashCommandDefinition;
