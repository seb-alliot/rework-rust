import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('help');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addStringOption(o =>
    o.setName('cmd')
      .setDescription(m.help_option_cmd_description({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.help_option_cmd_description({}, { locale: 'fr' }) })
      .setAutocomplete(true),
  );

export const helpCommand = { data } satisfies SlashCommandDefinition;
