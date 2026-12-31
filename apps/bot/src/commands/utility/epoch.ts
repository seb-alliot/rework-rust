import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b1_epoch');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addStringOption(option =>
    option
      .setName('value')
      .setDescription(m.b1_epoch_opt_value({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b1_epoch_opt_value({}, { locale: 'fr' }) })
      .setRequired(false)
  );

export const epochCommand = { data } satisfies SlashCommandDefinition;
