import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';

const meta = getCommandMetadata('b3_dice');
const miseMeta = getCommandMetadata('b3_dice_mise');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addIntegerOption(option =>
    option
      .setName(miseMeta.name)
      .setNameLocalizations(miseMeta.nameLocalizations)
      .setDescription(miseMeta.description)
      .setDescriptionLocalizations(miseMeta.descriptionLocalizations)
      .setRequired(true)
      .setMinValue(1)
  );

export const diceCommand = { data, } satisfies SlashCommandDefinition;
