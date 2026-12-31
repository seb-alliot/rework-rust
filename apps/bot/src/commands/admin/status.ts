import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('c6_status');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addStringOption(option =>
    option
      .setName('url')
      .setDescription(m.c6_status_opt_url({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c6_status_opt_url({}, { locale: 'fr' }) })
      .setRequired(true)
  );

export const statusCommand = { data } satisfies SlashCommandDefinition;
