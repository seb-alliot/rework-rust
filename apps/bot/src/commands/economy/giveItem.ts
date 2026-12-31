import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b2_giveitem');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addUserOption(option =>
    option
      .setName('membre')
      .setDescription(m.b2_giveitem_opt_membre({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b2_giveitem_opt_membre({}, { locale: 'fr' }) })
      .setRequired(true)
  )
  .addStringOption(option =>
    option
      .setName('objet')
      .setDescription(m.b2_giveitem_opt_objet({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b2_giveitem_opt_objet({}, { locale: 'fr' }) })
      .setRequired(true)
      .setAutocomplete(true)
  )
  .addIntegerOption(option =>
    option
      .setName('quantite')
      .setDescription(m.b2_giveitem_opt_quantite({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b2_giveitem_opt_quantite({}, { locale: 'fr' }) })
      .setRequired(false)
      .setMinValue(1)
  );

export const giveItemCommand = { data, } satisfies SlashCommandDefinition;
