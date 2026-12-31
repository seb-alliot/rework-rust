import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder, PermissionFlagsBits } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b2_clear');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.ManageMessages)
  .addIntegerOption((option) =>
    option
      .setName('nombre')
      .setDescription(m.b2_clear_opt_nombre({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b2_clear_opt_nombre({}, { locale: 'fr' }) })
      .setRequired(true)
      .setMinValue(1)
      .setMaxValue(100),
  )
  .addUserOption((option) =>
    option
      .setName('membre')
      .setDescription(m.b2_clear_opt_membre({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b2_clear_opt_membre({}, { locale: 'fr' }) })
      .setRequired(false),
  );

export const clearCommand = { data } satisfies SlashCommandDefinition;
