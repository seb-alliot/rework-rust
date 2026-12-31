import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder, PermissionFlagsBits } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b5_removeitem');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addUserOption(option =>
    option
      .setName('membre')
      .setDescription(m.b5_removeitem_opt_member({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_removeitem_opt_member({}, { locale: 'fr' }) })
      .setRequired(true)
  )
  .addStringOption(option =>
    option
      .setName('objet')
      .setDescription(m.b5_removeitem_opt_item({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_removeitem_opt_item({}, { locale: 'fr' }) })
      .setRequired(true)
      .setAutocomplete(true)
  )
  .addIntegerOption(option =>
    option
      .setName('quantite')
      .setDescription(m.b5_removeitem_opt_qty({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_removeitem_opt_qty({}, { locale: 'fr' }) })
      .setRequired(false)
      .setMinValue(1)
  )
  .setDefaultMemberPermissions(PermissionFlagsBits.Administrator);

export const removeItemCommand = { data, } satisfies SlashCommandDefinition;
