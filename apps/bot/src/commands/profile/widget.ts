import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';

const meta = getCommandMetadata('c5_widget');
const activerMeta = getCommandMetadata('c5_widget_activer');
const desactiverMeta = getCommandMetadata('c5_widget_desactiver');
const refreshMeta = getCommandMetadata('c5_widget_refresh');
const infoMeta = getCommandMetadata('c5_widget_info');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand((sub) =>
    sub
      .setName(activerMeta.name)
      .setNameLocalizations(activerMeta.nameLocalizations)
      .setDescription(activerMeta.description)
      .setDescriptionLocalizations(activerMeta.descriptionLocalizations),
  )
  .addSubcommand((sub) =>
    sub
      .setName(desactiverMeta.name)
      .setNameLocalizations(desactiverMeta.nameLocalizations)
      .setDescription(desactiverMeta.description)
      .setDescriptionLocalizations(desactiverMeta.descriptionLocalizations),
  )
  .addSubcommand((sub) =>
    sub
      .setName(refreshMeta.name)
      .setNameLocalizations(refreshMeta.nameLocalizations)
      .setDescription(refreshMeta.description)
      .setDescriptionLocalizations(refreshMeta.descriptionLocalizations),
  )
  .addSubcommand((sub) =>
    sub
      .setName(infoMeta.name)
      .setNameLocalizations(infoMeta.nameLocalizations)
      .setDescription(infoMeta.description)
      .setDescriptionLocalizations(infoMeta.descriptionLocalizations),
  );

export const widgetCommand: SlashCommandDefinition = { data, };
