import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('c2_meeting');
const checkinMeta = getCommandMetadata('c2_meeting_checkin');
const listMeta = getCommandMetadata('c2_meeting_list');
const syncMeta = getCommandMetadata('c2_meeting_sync');
const createMeta = getCommandMetadata('c2_meeting_create');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand(sub =>
    sub.setName(checkinMeta.name)
      .setNameLocalizations(checkinMeta.nameLocalizations)
      .setDescription(checkinMeta.description)
      .setDescriptionLocalizations(checkinMeta.descriptionLocalizations))
  .addSubcommand(sub =>
    sub.setName(listMeta.name)
      .setNameLocalizations(listMeta.nameLocalizations)
      .setDescription(listMeta.description)
      .setDescriptionLocalizations(listMeta.descriptionLocalizations))
  .addSubcommand(sub =>
    sub.setName(syncMeta.name)
      .setNameLocalizations(syncMeta.nameLocalizations)
      .setDescription(syncMeta.description)
      .setDescriptionLocalizations(syncMeta.descriptionLocalizations))
  .addSubcommand(sub =>
    sub.setName(createMeta.name)
      .setNameLocalizations(createMeta.nameLocalizations)
      .setDescription(createMeta.description)
      .setDescriptionLocalizations(createMeta.descriptionLocalizations)
      .addStringOption(opt => opt
        .setName('title')
        .setDescription(m.c2_meeting_create_opt_title({}, { locale: 'en' }))
        .setDescriptionLocalizations({ fr: m.c2_meeting_create_opt_title({}, { locale: 'fr' }) })
        .setRequired(true))
      .addStringOption(opt => opt
        .setName('date')
        .setDescription(m.c2_meeting_create_opt_date({}, { locale: 'en' }))
        .setDescriptionLocalizations({ fr: m.c2_meeting_create_opt_date({}, { locale: 'fr' }) })
        .setRequired(true))
      .addStringOption(opt => opt
        .setName('description')
        .setDescription(m.c2_meeting_create_opt_description({}, { locale: 'en' }))
        .setDescriptionLocalizations({ fr: m.c2_meeting_create_opt_description({}, { locale: 'fr' }) })
        .setRequired(false)));

export const meetingCommand = { data } satisfies SlashCommandDefinition;
