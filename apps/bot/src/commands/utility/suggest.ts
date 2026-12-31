import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { SUGGESTION_CATEGORY_NAME_MAX, SUGGESTION_TITLE_MAX } from '@kotbo/shared';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b5_suggest');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  // Sans texte, la fenêtre de proposition s'ouvre : plus de place qu'une option.
  .addStringOption((o) =>
    o
      .setName('suggestion')
      .setDescription(m.b5_suggest_option_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_suggest_option_desc({}, { locale: 'fr' }) })
      .setRequired(false)
  )
  .addStringOption((o) =>
    o
      .setName('title')
      .setNameLocalizations({ fr: 'titre' })
      .setDescription(m.b5_suggest_opt_title_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_suggest_opt_title_desc({}, { locale: 'fr' }) })
      .setMaxLength(SUGGESTION_TITLE_MAX)
      .setRequired(false)
  )
  // Les catégories sont propres à chaque serveur : proposées à la saisie.
  .addStringOption((o) =>
    o
      .setName('category')
      .setNameLocalizations({ fr: 'categorie' })
      .setDescription(m.b5_suggest_opt_category_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_suggest_opt_category_desc({}, { locale: 'fr' }) })
      .setMaxLength(SUGGESTION_CATEGORY_NAME_MAX)
      .setAutocomplete(true)
      .setRequired(false)
  );

export const suggestCommand = { data, } satisfies SlashCommandDefinition;
