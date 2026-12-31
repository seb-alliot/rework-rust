import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';

const meta = getCommandMetadata('b3_coins');
const membreMeta = getCommandMetadata('b3_coins_membre');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addUserOption(option =>
    option
      .setName(membreMeta.name)
      .setNameLocalizations(membreMeta.nameLocalizations)
      .setDescription(membreMeta.description)
      .setDescriptionLocalizations(membreMeta.descriptionLocalizations)
      .setRequired(false)
  );

export const coinsCommand = { data, } satisfies SlashCommandDefinition;
