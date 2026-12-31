import type { SlashCommandDefinition } from '../../commands.js';
import {
  SlashCommandBuilder,
  PermissionFlagsBits,
} from 'discord.js';
import {
  getCommandMetadata,
  localized,
} from '../../utils/i18n.js';

const meta = getCommandMetadata('sim');
const startMeta = getCommandMetadata('sim_start');
const stopMeta = getCommandMetadata('sim_stop');
const listMeta = getCommandMetadata('sim_list');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.ModerateMembers)
  .addSubcommand((sub) =>
    sub
      .setName(startMeta.name)
      .setNameLocalizations(startMeta.nameLocalizations)
      .setDescription(startMeta.description)
      .setDescriptionLocalizations(startMeta.descriptionLocalizations)
      // L'autocomplétion évite de faire copier un identifiant depuis le dashboard.
      .addStringOption((option) =>
        localized(option, 'sim_opt_scenario')
          .setRequired(true)
          .setAutocomplete(true)))
  .addSubcommand((sub) =>
    sub
      .setName(stopMeta.name)
      .setNameLocalizations(stopMeta.nameLocalizations)
      .setDescription(stopMeta.description)
      .setDescriptionLocalizations(stopMeta.descriptionLocalizations))
  .addSubcommand((sub) =>
    sub
      .setName(listMeta.name)
      .setNameLocalizations(listMeta.nameLocalizations)
      .setDescription(listMeta.description)
      .setDescriptionLocalizations(listMeta.descriptionLocalizations));

export const simulationCommand = { data } satisfies SlashCommandDefinition;
