import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b5_event');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand(sub =>
    sub
      .setName('resultat')
      .setDescription(m.b5_event_resultat_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_event_resultat_desc({}, { locale: 'fr' }) })
  );

export const eventCommand = { data } satisfies SlashCommandDefinition;
