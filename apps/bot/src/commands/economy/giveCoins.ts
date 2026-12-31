import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b5_givecoins');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addUserOption(option =>
    option
      .setName('membre')
      .setDescription(m.b5_givecoins_opt_member({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_givecoins_opt_member({}, { locale: 'fr' }) })
      .setRequired(true)
  )
  .addIntegerOption(option =>
    option
      .setName('montant')
      .setDescription(m.b5_givecoins_opt_amount({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_givecoins_opt_amount({}, { locale: 'fr' }) })
      .setRequired(true)
      .setMinValue(1)
  );

export const giveCoinsCommand = { data, } satisfies SlashCommandDefinition;
