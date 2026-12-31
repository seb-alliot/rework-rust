import { SlashCommandBuilder } from 'discord.js';
import type { SlashCommandDefinition } from '../../commands.js';
import { getCommandMetadata } from '../../utils/i18n.js';

/** La Tour : un seul panneau, comme `/rpg` et `/market`. Toute l'ascension se joue aux boutons. */
const meta = getCommandMetadata('tower_cmd');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations);

export const towerCommand = { data, } satisfies SlashCommandDefinition;
