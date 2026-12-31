import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b3_roulette');
const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addIntegerOption(option =>
    option
      .setName('mise')
      .setDescription(m.b3_roulette_opt_mise({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b3_roulette_opt_mise({}, { locale: 'fr' }) })
      .setRequired(true)
      .setMinValue(1)
  );

export const rouletteCommand = { data, } satisfies SlashCommandDefinition;
