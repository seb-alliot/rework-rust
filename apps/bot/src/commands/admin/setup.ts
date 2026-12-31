import type { SlashCommandDefinition } from '../../commands.js';
import {
  SlashCommandBuilder,
  PermissionFlagsBits,
} from 'discord.js';

import { getCommandMetadata } from '../../utils/i18n.js';

const meta = getCommandMetadata('c1_setup');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.Administrator);

export const setupCommand = { data } satisfies SlashCommandDefinition;
