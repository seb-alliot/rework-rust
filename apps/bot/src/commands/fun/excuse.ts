import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata, localized } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b2_excuse');

const EXCUSE_CATEGORIES = [
  'classiques', 'git_cicd', 'infra_cloud', 'frontend', 'backend',
  'dependencies', 'management', 'ai', 'hardware', 'bad_faith',
] as const;

const categoryChoice = (key: (typeof EXCUSE_CATEGORIES)[number]) => ({
  name: m[`b2_excuse_choice_${key}`]({}, { locale: 'en' }),
  name_localizations: { fr: m[`b2_excuse_choice_${key}`]({}, { locale: 'fr' }) },
  value: key,
});

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addStringOption((option) =>
    localized(option, 'b2_excuse_opt_category')
      .setRequired(false)
      .addChoices(...EXCUSE_CATEGORIES.map(categoryChoice)),
  );

export const excuseCommand = { data } satisfies SlashCommandDefinition;
