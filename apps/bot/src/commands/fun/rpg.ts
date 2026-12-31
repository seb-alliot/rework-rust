import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';

const meta = getCommandMetadata('rpg_hub');
const membreMeta = getCommandMetadata('rpg_hub_membre');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addUserOption((option) =>
    option
      .setName(membreMeta.name)
      .setNameLocalizations(membreMeta.nameLocalizations)
      .setDescription(membreMeta.description)
      .setDescriptionLocalizations(membreMeta.descriptionLocalizations)
      .setRequired(false),
  );

export const rpgCommand = { data, } satisfies SlashCommandDefinition;
