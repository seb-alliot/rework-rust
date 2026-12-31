import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder, PermissionFlagsBits } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';

const meta = getCommandMetadata('c1_config');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.Administrator);

export const configCommand = { data } satisfies SlashCommandDefinition;
