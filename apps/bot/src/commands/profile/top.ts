import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('c5_top');

const choice = (key: 'argent' | 'rpg' | 'items' | 'monstres' | 'peche') => ({
  name: m[`c5_top_choice_${key}`]({}, { locale: 'en' }),
  name_localizations: { fr: m[`c5_top_choice_${key}`]({}, { locale: 'fr' }) },
  value: key,
});

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addStringOption(option =>
    option
      .setName('type')
      .setDescription(m.c5_top_opt_type({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c5_top_opt_type({}, { locale: 'fr' }) })
      .setRequired(true)
      .addChoices(
        choice('argent'),
        choice('rpg'),
        choice('items'),
        choice('monstres'),
        choice('peche'),
      ),
  );

export const topCommand = { data, } satisfies SlashCommandDefinition;
