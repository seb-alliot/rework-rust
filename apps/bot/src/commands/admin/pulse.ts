import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';

const meta = getCommandMetadata('c1_pulse');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations);

export const pulseCommand = { data, } satisfies SlashCommandDefinition;
