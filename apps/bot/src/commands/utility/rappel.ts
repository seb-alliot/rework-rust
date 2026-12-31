import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder, ChannelType } from 'discord.js';
import { REMINDER_REPEATS, reminderRepeatLabel } from '../../services/staff/reminderRepeat.js';
import { getCommandMetadata } from '../../utils/i18n.js';

const meta = getCommandMetadata('c6_rappel');
const createMeta = getCommandMetadata('c6_rappel_create');
const createTempsMeta = getCommandMetadata('c6_rappel_create_temps');
const createMessageMeta = getCommandMetadata('c6_rappel_create_message');
const createSalonMeta = getCommandMetadata('c6_rappel_create_salon');
const createPlanningMeta = getCommandMetadata('c6_rappel_create_planning');
const createRepeatMeta = getCommandMetadata('c6_rappel_create_repeat');
const listMeta = getCommandMetadata('c6_rappel_list');
const deleteMeta = getCommandMetadata('c6_rappel_delete');
const deleteIdMeta = getCommandMetadata('c6_rappel_delete_id');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand((sub) =>
    sub
      .setName(createMeta.name)
      .setNameLocalizations(createMeta.nameLocalizations)
      .setDescription(createMeta.description)
      .setDescriptionLocalizations(createMeta.descriptionLocalizations)
      .addStringOption((option) =>
        option
          .setName(createTempsMeta.name)
          .setNameLocalizations(createTempsMeta.nameLocalizations)
          .setDescription(createTempsMeta.description)
          .setDescriptionLocalizations(createTempsMeta.descriptionLocalizations)
          .setRequired(true)
      )
      .addStringOption((option) =>
        option
          .setName(createMessageMeta.name)
          .setNameLocalizations(createMessageMeta.nameLocalizations)
          .setDescription(createMessageMeta.description)
          .setDescriptionLocalizations(createMessageMeta.descriptionLocalizations)
          .setRequired(true)
          .setMaxLength(500)
      )
      .addChannelOption((option) =>
        option
          .setName(createSalonMeta.name)
          .setNameLocalizations(createSalonMeta.nameLocalizations)
          .setDescription(createSalonMeta.description)
          .setDescriptionLocalizations(createSalonMeta.descriptionLocalizations)
          .addChannelTypes(ChannelType.GuildText)
          .setRequired(false)
      )
      .addStringOption((option) =>
        option
          .setName(createPlanningMeta.name)
          .setNameLocalizations(createPlanningMeta.nameLocalizations)
          .setDescription(createPlanningMeta.description)
          .setDescriptionLocalizations(createPlanningMeta.descriptionLocalizations)
          .setAutocomplete(true)
          .setRequired(false)
      )
      .addStringOption((option) =>
        option
          .setName(createRepeatMeta.name)
          .setNameLocalizations(createRepeatMeta.nameLocalizations)
          .setDescription(createRepeatMeta.description)
          .setDescriptionLocalizations(createRepeatMeta.descriptionLocalizations)
          .addChoices(...REMINDER_REPEATS.map((value) => ({
            name: reminderRepeatLabel(value, 'en') ?? value,
            name_localizations: { fr: reminderRepeatLabel(value, 'fr') ?? value },
            value,
          })))
          .setRequired(false)
      )
  )
  .addSubcommand((sub) =>
    sub
      .setName(listMeta.name)
      .setNameLocalizations(listMeta.nameLocalizations)
      .setDescription(listMeta.description)
      .setDescriptionLocalizations(listMeta.descriptionLocalizations)
  )
  .addSubcommand((sub) =>
    sub
      .setName(deleteMeta.name)
      .setNameLocalizations(deleteMeta.nameLocalizations)
      .setDescription(deleteMeta.description)
      .setDescriptionLocalizations(deleteMeta.descriptionLocalizations)
      .addStringOption((option) =>
        option
          .setName(deleteIdMeta.name)
          .setNameLocalizations(deleteIdMeta.nameLocalizations)
          .setDescription(deleteIdMeta.description)
          .setDescriptionLocalizations(deleteIdMeta.descriptionLocalizations)
          .setAutocomplete(true)
          .setRequired(true)
      )
  );

export const rappelCommand = { data, } satisfies SlashCommandDefinition;
